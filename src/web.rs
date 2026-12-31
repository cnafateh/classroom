use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use classroom_core::{Media, Participant, Room, StudentId, TeacherId};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    auth,
    media::{self, MediaService},
    storage,
};

#[path = "web_media.rs"]
mod media_routes;
use media_routes::{expire_media_guests, media_microphone, media_ticket, synchronize_media};
#[path = "web_admin.rs"]
mod admin_routes;
use admin_routes::{admin_add_teacher, admin_classes, admin_create, admin_edit, admin_teachers};

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;

const TEACHER_TTL: Duration = Duration::from_secs(8 * 60 * 60);
const GUEST_TTL: Duration = Duration::from_secs(90);
const LOGIN_WINDOW: Duration = Duration::from_secs(60);
const MAX_CLASSES_PER_TEACHER: i64 = 100;

pub struct Config {
    pub bind: SocketAddr,
    origin: String,
    authority: String,
    secure: bool,
    media: Option<MediaService>,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let bind = std::env::var("CLASSROOM_BIND")
            .unwrap_or_else(|_| "127.0.0.1:3100".into())
            .parse()?;
        let origin = std::env::var("CLASSROOM_ORIGIN").unwrap_or_else(|_| format!("http://{bind}"));
        let allow_local_http = match std::env::var("CLASSROOM_ALLOW_LOCAL_HTTP").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("false") => false,
            Ok("true") => true,
            _ => return Err("CLASSROOM_ALLOW_LOCAL_HTTP must be true or false".into()),
        };
        let mut config = Self::new(bind, origin, allow_local_http)?;
        config.media = MediaService::from_env(config.secure)?;
        Ok(config)
    }

    fn new(
        bind: SocketAddr,
        origin: String,
        allow_local_http: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let uri: Uri = origin.parse()?;
        let authority = uri
            .authority()
            .ok_or("Expected an origin with host")?
            .to_string();
        let loopback_origin = authority
            .parse::<SocketAddr>()
            .is_ok_and(|address| address.ip().is_loopback() && address.port() != 0);
        let secure = match uri.scheme_str() {
            Some("https") => true,
            Some("http") if loopback_origin && (bind.ip().is_loopback() || allow_local_http) => {
                false
            }
            _ => return Err("Use HTTPS or an exact loopback address for local HTTP".into()),
        };
        if origin != format!("{}://{authority}", uri.scheme_str().unwrap())
            || authority.contains('@')
        {
            return Err("CLASSROOM_ORIGIN must be an origin without a path or credentials".into());
        }
        Ok(Self {
            bind,
            origin,
            authority,
            secure,
            media: None,
        })
    }

    pub fn probe(&self) -> std::io::Result<()> {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpStream};

        let address = match self.bind.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => {
                SocketAddr::new(Ipv4Addr::LOCALHOST.into(), self.bind.port())
            }
            IpAddr::V6(ip) if ip.is_unspecified() => {
                SocketAddr::new(Ipv6Addr::LOCALHOST.into(), self.bind.port())
            }
            _ => self.bind,
        };
        let timeout = Duration::from_secs(2);
        let mut stream = TcpStream::connect_timeout(&address, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        write!(
            stream,
            "GET /healthz HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.authority
        )?;
        let mut status = String::new();
        BufReader::new(stream).take(80).read_line(&mut status)?;
        if status.split_whitespace().nth(1) != Some("204") {
            return Err(std::io::Error::other("Classroom is not ready"));
        }
        Ok(())
    }
}

#[derive(Clone)]
struct App {
    config: Arc<Config>,
    data: Arc<Mutex<Data>>,
    dummy_hash: Arc<str>,
    login_slots: Arc<tokio::sync::Semaphore>,
    media_operations: Arc<tokio::sync::Mutex<()>>,
}

struct Data {
    db: Connection,
    rooms: HashMap<i64, LiveRoom>,
    teachers: HashMap<String, (storage::Staff, Instant)>,
    guests: HashMap<String, Guest>,
    login_attempts: VecDeque<Instant>,
    guest_attempts: VecDeque<Instant>,
    next_guest: u64,
}

struct Guest {
    id: StudentId,
    room: i64,
    expires: Instant,
    in_media: bool,
}

struct LiveRoom {
    room: Room,
    ever_started: bool,
    generation: Option<String>,
    media_opened: bool,
    chat: VecDeque<Message>,
}

#[derive(Clone, Serialize)]
struct Message {
    name: String,
    text: String,
    teacher: bool,
}

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

type ResultApi<T> = Result<T, ApiError>;

fn bad() -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, "invalid_input")
}
fn unauthorized() -> ApiError {
    ApiError(StatusCode::UNAUTHORIZED, "login_required")
}
fn forbidden() -> ApiError {
    ApiError(StatusCode::FORBIDDEN, "forbidden")
}
fn missing() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "not_found")
}
fn busy() -> ApiError {
    ApiError(StatusCode::TOO_MANY_REQUESTS, "try_later")
}
fn internal() -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: &'static str,
        }
        (self.0, Json(Body { error: self.1 })).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(_: rusqlite::Error) -> Self {
        internal()
    }
}

impl App {
    fn data(&self) -> ResultApi<MutexGuard<'_, Data>> {
        let mut data = self.data.lock().map_err(|_| internal())?;
        data.prune();
        Ok(data)
    }
}

impl Data {
    fn prune(&mut self) {
        let now = Instant::now();
        self.teachers.retain(|_, (_, expiry)| *expiry > now);
        self.guests.retain(|_, guest| {
            if guest.expires > now {
                return true;
            }
            if let Some(live) = self.rooms.get_mut(&guest.room) {
                match live.room.active_session() {
                    Some(_) if guest.in_media => return true,
                    Some(session) => {
                        let _ = live.room.leave(session, guest.id);
                    }
                    None => {
                        let _ = live.room.cancel_wait(guest.id);
                    }
                }
            }
            false
        });
        self.rooms
            .retain(|_, live| live.ever_started || live.room.students().next().is_some());
        self.login_attempts
            .retain(|at| now.duration_since(*at) < LOGIN_WINDOW);
        self.guest_attempts
            .retain(|at| now.duration_since(*at) < LOGIN_WINDOW);
    }

    fn staff(&self, headers: &HeaderMap) -> ResultApi<storage::Staff> {
        cookie(headers, "teacher")
            .and_then(|token| self.teachers.get(token))
            .map(|(id, _)| *id)
            .ok_or_else(unauthorized)
    }

    fn teacher(&self, headers: &HeaderMap) -> ResultApi<i64> {
        let staff = self.staff(headers)?;
        if staff.admin {
            return Err(forbidden());
        }
        Ok(staff.id)
    }

    fn live(&mut self, class: &storage::Class) -> &mut LiveRoom {
        self.rooms.entry(class.id).or_insert_with(|| LiveRoom {
            room: Room::new(class.id as u64, TeacherId(class.teacher as u64)),
            ever_started: false,
            generation: None,
            media_opened: false,
            chat: VecDeque::new(),
        })
    }
}

fn cookie<'a>(headers: &'a HeaderMap, key: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
        .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn session_cookie(
    secure: bool,
    name: &str,
    token: &str,
    path: &str,
    ttl: Duration,
) -> ResultApi<HeaderMap> {
    let secure = if secure { "; Secure" } else { "" };
    let value = HeaderValue::from_str(&format!(
        "{name}={token}; Path={path}; Max-Age={}; HttpOnly; SameSite=Strict{secure}",
        ttl.as_secs()
    ))
    .map_err(|_| internal())?;
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, value);
    Ok(headers)
}

async fn protect(State(app): State<App>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let matches = |name: header::HeaderName, expected: &str| {
        headers.get(name).and_then(|value| value.to_str().ok()) == Some(expected)
    };
    let host_ok = matches(header::HOST, &app.config.authority)
        || (headers.get(header::HOST).is_none()
            && request
                .uri()
                .authority()
                .is_some_and(|authority| authority.as_str() == app.config.authority));
    if !host_ok
        || (request.method() == Method::POST && !matches(header::ORIGIN, &app.config.origin))
    {
        return forbidden().into_response();
    }

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    let mut policy = String::from(
        "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'; connect-src 'self'",
    );
    if let Some(media) = &app.config.media {
        let (ws, http) = media.connect_origins();
        policy.push_str(&format!(" {ws} {http}"));
    }
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&policy).expect("validated media origins"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(self), microphone=(self), geolocation=()"),
    );
    if app.config.secure {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    response
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    username: String,
    password: String,
}

async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> ResultApi<(HeaderMap, StatusCode)> {
    if !auth::valid_username(&input.username) || input.password.len() > 512 {
        return Err(unauthorized());
    }
    let slot = app
        .login_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let account = {
        let mut data = app.data()?;
        if data.login_attempts.len() >= 30 || data.teachers.len() >= 1024 {
            return Err(busy());
        }
        data.login_attempts.push_back(Instant::now());
        storage::teacher(&data.db, &input.username)?
    };
    let dummy = app.dummy_hash.clone();
    let authenticated = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let hash = account.as_ref().map_or(&*dummy, |(_, hash)| hash);
        if auth::verify(&input.password, hash) {
            account.map(|(id, _)| id)
        } else {
            None
        }
    })
    .await
    .map_err(|_| internal())?
    .ok_or_else(unauthorized)?;
    let token = auth::random_id::<32>().map_err(|_| internal())?;
    let cookies = session_cookie(app.config.secure, "teacher", &token, "/", TEACHER_TTL)?;
    let mut data = app.data()?;
    if let Some(previous) = cookie(&headers, "teacher") {
        data.teachers.remove(previous);
    }
    data.teachers
        .insert(token, (authenticated, Instant::now() + TEACHER_TTL));
    Ok((cookies, StatusCode::NO_CONTENT))
}

async fn logout(State(app): State<App>, headers: HeaderMap) -> ResultApi<(HeaderMap, StatusCode)> {
    if let Some(token) = cookie(&headers, "teacher") {
        app.data()?.teachers.remove(token);
    }
    let cookie = session_cookie(app.config.secure, "teacher", "", "/", Duration::ZERO)?;
    Ok((cookie, StatusCode::NO_CONTENT))
}

async fn profile(State(app): State<App>, headers: HeaderMap) -> ResultApi<Response> {
    let staff = app.data()?.staff(&headers)?;
    Ok(
        Json(serde_json::json!({ "role": if staff.admin { "admin" } else { "teacher" } }))
            .into_response(),
    )
}

async fn classes(
    State(app): State<App>,
    headers: HeaderMap,
) -> ResultApi<Json<Vec<storage::Class>>> {
    let data = app.data()?;
    Ok(Json(storage::classes(&data.db, data.teacher(&headers)?)?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

fn clean_text(value: &str, size: usize) -> ResultApi<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > size || value.chars().any(char::is_control) {
        return Err(bad());
    }
    Ok(value)
}

async fn create(
    State(app): State<App>,
    headers: HeaderMap,
    Json(input): Json<Named>,
) -> ResultApi<(StatusCode, Json<storage::Class>)> {
    let title = clean_text(&input.name, 100)?.to_owned();
    let slug = auth::random_id::<16>().map_err(|_| internal())?;
    let data = app.data()?;
    let who = data.teacher(&headers)?;
    if storage::class_count(&data.db, who)? >= MAX_CLASSES_PER_TEACHER {
        return Err(busy());
    }
    Ok((
        StatusCode::CREATED,
        Json(storage::create(&data.db, who, slug, title)?),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Join {
    name: String,
    password: Option<String>,
}

async fn join(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Join>,
) -> ResultApi<(HeaderMap, StatusCode)> {
    let name = clean_text(&input.name, 64)?;
    let checked_hash = storage::class(&app.data()?.db, &slug)?
        .ok_or_else(missing)?
        .password_hash;
    let password_error = || ApiError(StatusCode::FORBIDDEN, "class_password_required");
    if let Some(hash) = checked_hash.clone() {
        let password = input
            .password
            .filter(|value| auth::valid_password(value))
            .ok_or_else(password_error)?;
        let slot = app
            .login_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| busy())?;
        {
            let mut data = app.data()?;
            if data.guest_attempts.len() >= 120 {
                return Err(busy());
            }
            data.guest_attempts.push_back(Instant::now());
        }
        let verified = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            auth::verify(&password, &hash)
        })
        .await
        .map_err(|_| internal())?;
        if !verified {
            return Err(password_error());
        }
    }
    let mut data = app.data()?;
    let class = storage::class(&data.db, &slug)?.ok_or_else(missing)?;
    if class.password_hash != checked_hash {
        return Err(ApiError(StatusCode::CONFLICT, "room_changed"));
    }
    if data.teacher(&headers).ok() == Some(class.teacher) {
        return Err(forbidden());
    }
    let cookie_name = "guest";
    let current = cookie(&headers, cookie_name).and_then(|key| {
        data.guests
            .get(key)
            .filter(|guest| guest.room == class.id)
            .map(|guest| (key.to_owned(), guest.id))
    });
    let (token, id) = match current {
        Some(session) => session,
        None => {
            if data.guests.len() >= 4096 {
                return Err(busy());
            }
            data.next_guest = data.next_guest.checked_add(1).ok_or_else(internal)?;
            (
                auth::random_id::<32>().map_err(|_| internal())?,
                StudentId(data.next_guest),
            )
        }
    };
    data.live(&class)
        .room
        .enter(id, name)
        .map_err(|error| match error {
            classroom_core::Error::Full => ApiError(StatusCode::CONFLICT, "room_full"),
            _ => bad(),
        })?;
    let in_media = data.guests.get(&token).is_some_and(|guest| guest.in_media);
    data.guests.insert(
        token.clone(),
        Guest {
            id,
            room: class.id,
            expires: Instant::now() + GUEST_TTL,
            in_media,
        },
    );
    let headers = session_cookie(
        app.config.secure,
        cookie_name,
        &token,
        &format!("/api/classes/{slug}"),
        Duration::from_secs(8 * 60 * 60),
    )?;
    Ok((headers, StatusCode::NO_CONTENT))
}

#[derive(Serialize)]
struct Person<'a> {
    id: u64,
    name: &'a str,
}

#[derive(Serialize)]
struct View<'a> {
    title: &'a str,
    password_required: bool,
    attendee_count: usize,
    status: &'static str,
    role: &'static str,
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    queue: Vec<Person<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    people: Vec<Person<'a>>,
    speaking: bool,
    hand_raised: bool,
    speaker: Option<u64>,
    generation: Option<&'a str>,
    media_enabled: bool,
    chat: Vec<&'a Message>,
}

fn guest(data: &mut Data, headers: &HeaderMap, room: i64) -> Option<StudentId> {
    let guest = data.guests.get_mut(cookie(headers, "guest")?)?;
    if guest.room != room {
        return None;
    }
    guest.expires = Instant::now() + GUEST_TTL;
    Some(guest.id)
}

async fn view(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> ResultApi<Response> {
    let mut data = app.data()?;
    let class = storage::class(&data.db, &slug)?.ok_or_else(missing)?;
    let host = data.teacher(&headers).ok() == Some(class.teacher);
    let id = guest(&mut data, &headers, class.id);
    let live = data.rooms.get(&class.id);
    let active = live.and_then(|live| live.room.active_session());
    let name = id.and_then(|id| live?.room.student_name(id));
    let visible = host || name.is_some();
    let queue = if host {
        live.and_then(|live| {
            live.room.queue(active?).ok().map(|ids| {
                ids.into_iter()
                    .filter_map(|id| {
                        live.room
                            .student_name(id)
                            .map(|name| Person { id: id.0, name })
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    let people = if host {
        live.map(|l| {
            l.room
                .students()
                .map(|(id, name)| Person { id: id.0, name })
                .collect()
        })
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    let speaker = live.and_then(|live| live.room.speaker());
    Ok(Json(View {
        title: &class.title,
        password_required: class.password_hash.is_some(),
        attendee_count: if visible {
            live.map_or(0, |live| live.room.students().count())
        } else {
            0
        },
        status: if active.is_some() {
            "live"
        } else if live.is_some_and(|live| live.ever_started) {
            "ended"
        } else {
            "waiting"
        },
        role: if host {
            "teacher"
        } else if name.is_some() {
            "student"
        } else {
            "visitor"
        },
        name,
        queue,
        people,
        speaking: id.is_some() && speaker == id,
        hand_raised: id
            .zip(live)
            .is_some_and(|(id, live)| live.room.hand_raised(id)),
        speaker: if host { speaker.map(|id| id.0) } else { None },
        generation: if visible {
            live.and_then(|live| live.generation.as_deref())
        } else {
            None
        },
        media_enabled: app.config.media.is_some(),
        chat: if visible {
            live.map(|live| live.chat.iter().collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        },
    })
    .into_response())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Start,
    End,
    Raise,
    Lower,
    Leave,
    Grant { id: u64 },
    Revoke,
    Remove { id: u64 },
    Message { text: String },
}

#[derive(Deserialize)]
struct Command {
    generation: Option<String>,
    #[serde(flatten)]
    action: Action,
}

async fn act(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(command): Json<Command>,
) -> ResultApi<StatusCode> {
    if app.config.media.is_none() {
        return apply_command(&app, &slug, &headers, command);
    }
    // Once an SFU command is sent, finishing the app-side transition must not
    // depend on the browser keeping its HTTP request open.
    tokio::spawn(async move {
        let _operation = app.media_operations.lock().await;
        synchronize_media(&app, &slug, &headers, &command).await?;
        apply_command(&app, &slug, &headers, command)
    })
    .await
    .map_err(|_| internal())?
}

fn apply_command(
    app: &App,
    slug: &str,
    headers: &HeaderMap,
    command: Command,
) -> ResultApi<StatusCode> {
    let Command { generation, action } = command;
    let mut data = app.data()?;
    let class = storage::class(&data.db, slug)?.ok_or_else(missing)?;
    let signed_in = data.staff(headers).ok();
    let host = signed_in.is_some_and(|staff| !staff.admin && staff.id == class.teacher);
    let student = guest(&mut data, headers, class.id);
    if !host && student.is_none() {
        return Err(if signed_in.is_some() {
            forbidden()
        } else {
            unauthorized()
        });
    }

    let teacher = TeacherId(class.teacher as u64);
    let room = data.live(&class);
    if matches!(action, Action::Start) {
        if !host {
            return Err(forbidden());
        }
        if room.generation.is_none() {
            let generation = auth::random_id::<16>().map_err(|_| internal())?;
            room.room.start(teacher).map_err(|_| internal())?;
            room.generation = Some(generation);
        }
        room.ever_started = true;
        return Ok(StatusCode::NO_CONTENT);
    }
    if matches!(action, Action::Leave) {
        let id = student.ok_or_else(forbidden)?;
        if let Some(session) = room.room.active_session() {
            let _ = room.room.leave(session, id);
        } else {
            let _ = room.room.cancel_wait(id);
        }
        if let Some(token) = cookie(headers, "guest") {
            data.guests.remove(token);
        }
        return Ok(StatusCode::NO_CONTENT);
    }
    let session = room
        .room
        .active_session()
        .ok_or(ApiError(StatusCode::CONFLICT, "not_started"))?;
    if generation != room.generation {
        return Err(ApiError(StatusCode::CONFLICT, "room_changed"));
    }
    let ending = matches!(action, Action::End);
    let mut remove = None;
    let result = match action {
        Action::End if host => {
            room.chat.clear();
            room.room.end(teacher, session).map_err(|_| internal())?;
            room.generation = None;
            room.media_opened = false;
            Ok(())
        }
        Action::Raise if !host => room
            .room
            .raise_hand(session, student.ok_or_else(forbidden)?),
        Action::Lower if !host => room
            .room
            .lower_hand(session, student.ok_or_else(forbidden)?),
        Action::Grant { id } if host => room.room.grant_audio(teacher, session, StudentId(id)),
        Action::Revoke if host => room.room.revoke_audio(teacher, session),
        Action::Remove { id } if host => {
            remove = Some(StudentId(id));
            room.room.leave(session, StudentId(id))
        }
        Action::Message { text } => {
            let name = if host {
                "مدرس"
            } else {
                room.room
                    .student_name(student.ok_or_else(forbidden)?)
                    .ok_or_else(forbidden)?
            };
            let text = clean_text(&text, 500)?.to_owned();
            if room.chat.len() >= 40 {
                room.chat.pop_front();
            }
            room.chat.push_back(Message {
                name: name.to_owned(),
                text,
                teacher: host,
            });
            Ok(())
        }
        _ => return Err(forbidden()),
    };
    result.map_err(|_| ApiError(StatusCode::CONFLICT, "room_changed"))?;
    if ending {
        data.guests.retain(|_, guest| guest.room != class.id);
    } else if let Some(id) = remove {
        data.guests.retain(|_, guest| guest.id != id);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn media_sdk_asset(headers: HeaderMap) -> Response {
    let mut gzip = None;
    let mut identity = None;
    let mut wildcard = None;
    for entry in headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|value| value.split(','))
    {
        let (coding, parameters) = entry.trim().split_once(';').unwrap_or((entry.trim(), ""));
        let target = if coding.trim().eq_ignore_ascii_case("gzip") {
            &mut gzip
        } else if coding.trim().eq_ignore_ascii_case("identity") {
            &mut identity
        } else if coding.trim() == "*" {
            &mut wildcard
        } else {
            continue;
        };
        let quality = if parameters.is_empty() {
            1.0
        } else {
            parameters
                .trim()
                .split_once('=')
                .filter(|(key, _)| key.trim().eq_ignore_ascii_case("q"))
                .and_then(|(_, value)| value.trim().parse::<f32>().ok())
                .filter(|value| (0.0..=1.0).contains(value))
                .unwrap_or(0.0)
        };
        *target = Some(quality);
    }
    let gzip = gzip.or(wildcard).unwrap_or(0.0);
    let identity = identity.unwrap_or(if wildcard == Some(0.0) { 0.0 } else { 1.0 });
    let compressed = gzip > 0.0 && gzip >= identity;
    let body: &[u8] = if compressed {
        include_bytes!("../web/vendor/livekit-client-2.26.3.js.gz")
    } else if identity > 0.0 {
        include_bytes!("../web/vendor/livekit-client-2.26.3.js")
    } else {
        return (
            StatusCode::NOT_ACCEPTABLE,
            [(header::VARY, "Accept-Encoding")],
        )
            .into_response();
    };
    let mut response = (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            (header::VARY, "Accept-Encoding"),
        ],
        body,
    )
        .into_response();
    if compressed {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    response
}

pub fn app(config: Config, db: Connection) -> Result<Router, Box<dyn std::error::Error>> {
    let dummy_hash = auth::hash_password(&auth::random_id::<32>()?)?;
    let state = App {
        config: Arc::new(config),
        data: Arc::new(Mutex::new(Data {
            db,
            rooms: HashMap::new(),
            teachers: HashMap::new(),
            guests: HashMap::new(),
            login_attempts: VecDeque::new(),
            guest_attempts: VecDeque::new(),
            next_guest: 0,
        })),
        dummy_hash: dummy_hash.into(),
        login_slots: Arc::new(tokio::sync::Semaphore::new(2)),
        media_operations: Arc::new(tokio::sync::Mutex::new(())),
    };
    if state.config.media.is_some() {
        tokio::spawn(expire_media_guests(state.clone()));
    }
    async fn page() -> Html<&'static str> {
        Html(include_str!("../web/index.html"))
    }
    Ok(Router::new()
        .route("/", get(page))
        .route("/class/{slug}", get(page))
        .route(
            "/favicon.ico",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/x-icon")],
                    &include_bytes!("../web/favicon.ico")[..],
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route(
            "/media.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/media.js"),
                )
            }),
        )
        .route(
            "/admin.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/admin.js"),
                )
            }),
        )
        .route("/vendor/livekit-client-2.26.3.js", get(media_sdk_asset))
        .route(
            "/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/style.css"),
                )
            }),
        )
        .route(
            "/fonts/vazirmatn.woff2",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "font/woff2")],
                    &include_bytes!("../web/fonts/vazirmatn.woff2")[..],
                )
            }),
        )
        .route("/healthz", get(|| async { StatusCode::NO_CONTENT }))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/profile", get(profile))
        .route(
            "/api/admin/teachers",
            get(admin_teachers).post(admin_add_teacher),
        )
        .route("/api/admin/classes", get(admin_classes).post(admin_create))
        .route("/api/admin/classes/{slug}", post(admin_edit))
        .route("/api/classes", get(classes).post(create))
        .route("/api/classes/{slug}", get(view))
        .route("/api/classes/{slug}/join", post(join))
        .route("/api/classes/{slug}/action", post(act))
        .route("/api/classes/{slug}/media", post(media_ticket))
        .route(
            "/api/classes/{slug}/media/microphone",
            post(media_microphone),
        )
        .layer(DefaultBodyLimit::max(8192))
        .layer(middleware::from_fn_with_state(state.clone(), protect))
        .with_state(state))
}
