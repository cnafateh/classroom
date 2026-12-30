use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LessonRequest {
    generation: String,
}

struct MediaMember {
    room: String,
    class: i64,
    identity: String,
    role: Media,
}

fn guest_identity(id: StudentId) -> String {
    format!("guest-{}", id.0)
}

fn room_name(generation: &str) -> String {
    format!("classroom-{generation}")
}

fn unavailable() -> ApiError {
    ApiError(StatusCode::SERVICE_UNAVAILABLE, "media_unavailable")
}

fn media_disabled() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "media_disabled")
}

fn membership(
    app: &App,
    slug: &str,
    headers: &HeaderMap,
    input: &LessonRequest,
) -> ResultApi<MediaMember> {
    let mut data = app.data()?;
    let class = storage::class(&data.db, slug)?.ok_or_else(missing)?;
    let host = data.teacher(headers).ok() == Some(class.teacher);
    let student = guest(&mut data, headers, class.id);
    let (participant, identity) = if host {
        (
            Participant::Teacher(TeacherId(class.teacher as u64)),
            "teacher".into(),
        )
    } else {
        let id = student.ok_or_else(forbidden)?;
        (Participant::Student(id), guest_identity(id))
    };
    let live = data.rooms.get(&class.id).ok_or_else(changed)?;
    if live.generation.as_deref() != Some(&input.generation) {
        return Err(changed());
    }
    let session = live.room.active_session().ok_or_else(changed)?;
    let role = live
        .room
        .media(session, participant)
        .map_err(|_| forbidden())?;
    Ok(MediaMember {
        room: room_name(&input.generation),
        class: class.id,
        identity,
        role,
    })
}

fn changed() -> ApiError {
    ApiError(StatusCode::CONFLICT, "room_changed")
}

pub(super) async fn media_ticket(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(input): Json<LessonRequest>,
) -> ResultApi<Response> {
    let media = app.config.media.as_ref().ok_or_else(media_disabled)?;
    let _operation = app.media_operations.lock().await;
    let member = membership(&app, &slug, &headers, &input)?;
    // Record the intent before the SFU call. End can clean up even if a reply
    // was lost after the room was created.
    if let Some(live) = app.data()?.rooms.get_mut(&member.class) {
        live.media_opened = true;
    }
    media.open(&member.room).await.map_err(|_| unavailable())?;
    let presenter = member.role == Media::Presenter;
    let ticket = media
        .ticket(&member.room, &member.identity, presenter)
        .map_err(|_| unavailable())?;
    if !presenter
        && let Some(key) = cookie(&headers, "guest")
        && let Some(guest) = app.data()?.guests.get_mut(key)
    {
        guest.in_media = true;
    }
    Ok(Json(ticket).into_response())
}

pub(super) async fn media_microphone(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(input): Json<LessonRequest>,
) -> ResultApi<StatusCode> {
    let media = app.config.media.as_ref().ok_or_else(media_disabled)?;
    let _operation = app.media_operations.lock().await;
    let member = membership(&app, &slug, &headers, &input)?;
    if member.role != Media::MaySpeak {
        return Err(forbidden());
    }
    media
        .microphone(&member.room, &member.identity, true)
        .await
        .map_err(|error| {
            if error == media::MediaError::Absent {
                ApiError(StatusCode::CONFLICT, "media_not_connected")
            } else {
                unavailable()
            }
        })?;
    Ok(StatusCode::NO_CONTENT)
}

enum MediaChange {
    Close(String),
    Remove(String, StudentId),
    Revoke(String, StudentId),
}

fn pending_change(
    app: &App,
    slug: &str,
    headers: &HeaderMap,
    command: &Command,
) -> ResultApi<Option<MediaChange>> {
    if !matches!(
        command.action,
        Action::End | Action::Remove { .. } | Action::Revoke | Action::Leave
    ) {
        return Ok(None);
    }
    let data = app.data()?;
    let class = storage::class(&data.db, slug)?.ok_or_else(missing)?;
    let Some(live) = data.rooms.get(&class.id).filter(|live| live.media_opened) else {
        return Ok(None);
    };
    let Some(generation) = &live.generation else {
        return Ok(None);
    };
    if matches!(command.action, Action::Leave) {
        return Ok(cookie(headers, "guest")
            .and_then(|key| data.guests.get(key))
            .filter(|guest| guest.room == class.id && guest.in_media)
            .map(|guest| MediaChange::Remove(room_name(generation), guest.id)));
    }
    if data.teacher(headers).ok() != Some(class.teacher)
        || command.generation.as_ref() != Some(generation)
    {
        return Ok(None);
    }
    Ok(match command.action {
        Action::End => Some(MediaChange::Close(room_name(generation))),
        Action::Revoke => live
            .room
            .speaker()
            .map(|id| MediaChange::Revoke(room_name(generation), id)),
        Action::Remove { id } if live.room.student_name(StudentId(id)).is_some() => {
            Some(MediaChange::Remove(room_name(generation), StudentId(id)))
        }
        _ => None,
    })
}

pub(super) async fn synchronize_media(
    app: &App,
    slug: &str,
    headers: &HeaderMap,
    command: &Command,
) -> ResultApi<()> {
    let Some(media) = &app.config.media else {
        return Ok(());
    };
    match pending_change(app, slug, headers, command)? {
        Some(MediaChange::Close(room)) => media.close(&room).await,
        Some(MediaChange::Remove(room, id)) => media.remove(&room, &guest_identity(id)).await,
        Some(MediaChange::Revoke(room, id)) => {
            media.microphone(&room, &guest_identity(id), false).await
        }
        None => return Ok(()),
    }
    .map_err(|_| unavailable())
}

pub(super) async fn expire_media_guests(app: App) {
    let Some(media) = &app.config.media else {
        return;
    };
    let mut cycle = tokio::time::interval(Duration::from_secs(15));
    cycle.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        cycle.tick().await;
        let keys: Vec<_> = {
            let Ok(data) = app.data() else { return };
            data.guests
                .iter()
                .filter(|(_, guest)| guest.in_media && guest.expires <= Instant::now())
                .map(|(key, _)| key.clone())
                .take(16)
                .collect()
        };
        for key in keys {
            let _operation = app.media_operations.lock().await;
            let Some((room, id)) = expired_media_guest(&app, &key) else {
                continue;
            };
            let Ok(connected) = media.present(&room, &guest_identity(id)).await else {
                continue;
            };
            let Ok(mut data) = app.data() else { return };
            if let Some(guest) = data
                .guests
                .get_mut(&key)
                .filter(|guest| guest.expires <= Instant::now())
            {
                if connected {
                    guest.expires = Instant::now() + GUEST_TTL;
                } else {
                    guest.in_media = false;
                    data.prune();
                }
            }
        }
    }
}

fn expired_media_guest(app: &App, key: &str) -> Option<(String, StudentId)> {
    let data = app.data().ok()?;
    let guest = data
        .guests
        .get(key)
        .filter(|guest| guest.in_media && guest.expires <= Instant::now())?;
    let generation = data.rooms.get(&guest.room)?.generation.as_deref()?;
    Some((room_name(generation), guest.id))
}
