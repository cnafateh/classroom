use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{Config, app};
use crate::{auth, storage};

const ORIGIN: &str = "http://127.0.0.1:3100";
const PASSWORD: &str = "local integration password";

async fn fixture() -> Router {
    fixture_for(ORIGIN)
}

fn fixture_for(origin: &str) -> Router {
    let db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let password = auth::hash_password(PASSWORD).unwrap();
    storage::add_teacher(&db, "teacher-a", &password).unwrap();
    storage::add_teacher(&db, "teacher-b", &password).unwrap();
    storage::add_staff(&db, "administrator", &password, true).unwrap();
    let config = Config::new("127.0.0.1:3100".parse().unwrap(), origin.into(), false).unwrap();
    app(config, db).unwrap()
}

async fn request(
    server: &Router,
    path: &str,
    cookie: &str,
    data: Option<Value>,
) -> (StatusCode, String, Value) {
    let mut builder = Request::builder()
        .uri(path)
        .header(header::HOST, "127.0.0.1:3100");
    if !cookie.is_empty() {
        builder = builder.header(header::COOKIE, cookie);
    }
    let req = match data {
        Some(data) => builder
            .method("POST")
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(data.to_string())),
        None => builder.body(Body::empty()),
    }
    .unwrap();
    let response = server.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .map(|h| h.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let body = to_bytes(response.into_body(), 65_536).await.unwrap();
    (
        status,
        cookie,
        serde_json::from_slice(&body).unwrap_or(Value::Null),
    )
}

async fn teacher(server: &Router, name: &str) -> String {
    let (status, cookie, _) = request(
        server,
        "/api/login",
        "",
        Some(json!({"username":name, "password":PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Strict"));
    cookie.split(';').next().unwrap().into()
}

#[tokio::test]
async fn admin_assigns_teacher_and_controls_guest_password() {
    let server = fixture().await;
    let admin = teacher(&server, "administrator").await;
    let outsider = teacher(&server, "teacher-b").await;
    let accounts = "/api/admin/teachers";
    let classes = "/api/admin/classes";
    let new_teacher = json!({"username":"new-teacher","password":PASSWORD});
    assert_eq!(
        request(&server, accounts, &outsider, Some(new_teacher.clone()))
            .await
            .0,
        403
    );
    let (status, _, created) = request(&server, accounts, &admin, Some(new_teacher.clone())).await;
    assert_eq!(status, 201);
    assert_eq!(created["username"], "new-teacher");
    assert!(created["id"].is_number());
    assert_eq!(
        request(&server, accounts, &admin, Some(new_teacher))
            .await
            .0,
        409
    );
    assert_eq!(
        request(&server, "/api/profile", &admin, None).await.2["role"],
        "admin"
    );
    let people = request(&server, accounts, &admin, None).await.2;
    let id = people
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["username"] == "new-teacher")
        .unwrap()["id"]
        .clone();
    let policy =
        json!({"name":"کلاس رمزدار","teacher_id":id,"password_required":true,"password":PASSWORD});
    assert_eq!(
        request(&server, classes, &outsider, Some(policy.clone()))
            .await
            .0,
        403
    );
    let (status, _, class) = request(&server, classes, &admin, Some(policy)).await;
    assert_eq!(status, 201);
    assert_eq!(class["password_required"], true);
    assert!(class.get("password_hash").is_none());
    let slug = class["slug"].as_str().unwrap();
    let room = format!("/api/classes/{slug}");
    let join = format!("{room}/join");
    let action = format!("{room}/action");
    let settings = format!("{classes}/{slug}");
    let open = json!({"name":"کلاس باز","teacher_id":id,"password_required":false});
    assert_eq!(
        request(&server, &room, "", None).await.2["password_required"],
        true
    );
    for payload in [
        json!({"name":"دانشجو"}),
        json!({"name":"دانشجو","password":"incorrect long password"}),
    ] {
        let (status, cookie, response) = request(&server, &join, "", Some(payload)).await;
        assert_eq!(status, 403);
        assert!(cookie.is_empty());
        assert_eq!(response["error"], "class_password_required");
    }
    let (status, cookie, _) = request(
        &server,
        &join,
        "",
        Some(json!({"name":"دانشجو","password":PASSWORD})),
    )
    .await;
    assert_eq!(status, 204);
    let guest = cookie.split(';').next().unwrap();
    assert_eq!(
        request(&server, &settings, &admin, Some(open.clone()))
            .await
            .0,
        200
    );
    assert_eq!(
        request(&server, &room, guest, None).await.2["role"],
        "visitor"
    );
    assert_eq!(
        request(&server, &join, "", Some(json!({"name":"دانشجو"})))
            .await
            .0,
        204
    );
    for user in [&outsider, &admin] {
        assert_eq!(
            request(&server, &action, user, Some(json!({"action":"start"})))
                .await
                .0,
            403
        );
    }
    let assigned = teacher(&server, "new-teacher").await;
    assert_eq!(
        request(&server, &action, &assigned, Some(json!({"action":"start"})))
            .await
            .0,
        204
    );
    assert_eq!(
        request(&server, &settings, &admin, Some(open)).await.2["error"],
        "class_is_live"
    );
}

#[test]
fn version_one_database_preserves_existing_accounts_and_links() {
    let path = std::env::temp_dir().join(format!(
        "classroom-v1-{}.db",
        auth::random_id::<8>().unwrap()
    ));
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE teachers (id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, password_hash TEXT NOT NULL) STRICT;
         CREATE TABLE classes (id INTEGER PRIMARY KEY, teacher_id INTEGER NOT NULL REFERENCES teachers(id), slug TEXT NOT NULL UNIQUE, title TEXT NOT NULL) STRICT;
         INSERT INTO teachers VALUES (1, 'legacy-teacher', 'existing hash');
         INSERT INTO classes VALUES (1, 1, 'legacy-link', 'Legacy class');
         PRAGMA user_version = 1;"
    ).unwrap();
    drop(db);
    let db = storage::open(&path).unwrap();
    let (staff, hash) = storage::teacher(&db, "legacy-teacher").unwrap().unwrap();
    assert!(!staff.admin);
    assert_eq!(hash, "existing hash");
    let class = storage::class(&db, "legacy-link").unwrap().unwrap();
    assert_eq!(class.teacher, staff.id);
    assert!(class.password_hash.is_none());
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn student_waits_teacher_starts_and_stale_actions_are_rejected() {
    let server = fixture().await;
    let a = teacher(&server, "teacher-a").await;
    let b = teacher(&server, "teacher-b").await;
    let (status, _, class) =
        request(&server, "/api/classes", &a, Some(json!({"name":"آزمایش"}))).await;
    assert_eq!(status, 201);
    let room = format!("/api/classes/{}", class["slug"].as_str().unwrap());
    let action = format!("{room}/action");
    let join = format!("{room}/join");

    let (status, cookie, _) = request(&server, &join, "", Some(json!({"name":"دانشجو"}))).await;
    assert_eq!(status, 204);
    let student = cookie.split(';').next().unwrap();
    let (_, _, view) = request(&server, &room, student, None).await;
    assert_eq!(view["status"], "waiting");
    assert_eq!(view["role"], "student");
    for identity in [student, &b] {
        assert_eq!(
            request(&server, &action, identity, Some(json!({"action":"start"})))
                .await
                .0,
            403
        );
    }
    assert_eq!(
        request(&server, &action, &a, Some(json!({"action":"start"})))
            .await
            .0,
        204
    );
    let (_, _, view) = request(&server, &room, student, None).await;
    assert_eq!(view["status"], "live");
    assert_eq!(view["role"], "student");
    let generation = view["generation"].clone();
    assert_eq!(
        request(
            &server,
            &action,
            student,
            Some(json!({"action":"raise","generation":generation}))
        )
        .await
        .0,
        204
    );
    let (_, _, teacher_view) = request(&server, &room, &a, None).await;
    let id = &teacher_view["queue"][0]["id"];
    assert_eq!(
        request(
            &server,
            &action,
            &a,
            Some(json!({"action":"grant","id":id,"generation":generation}))
        )
        .await
        .0,
        204
    );
    assert_eq!(
        request(&server, &room, student, None).await.2["speaking"],
        true
    );
    assert_eq!(
        request(
            &server,
            &action,
            &a,
            Some(json!({"action":"end","generation":generation}))
        )
        .await
        .0,
        204
    );
    assert_eq!(
        request(&server, &room, student, None).await.2["role"],
        "visitor"
    );
    assert_eq!(
        request(&server, &action, &a, Some(json!({"action":"start"})))
            .await
            .0,
        204
    );
    assert_eq!(
        request(
            &server,
            &action,
            &a,
            Some(json!({"action":"end","generation":generation}))
        )
        .await
        .0,
        409
    );
}

#[tokio::test]
async fn browser_mutations_require_configured_origin() {
    let server = fixture().await;
    let request = Request::builder()
        .method("POST")
        .uri("/api/logout")
        .header(header::HOST, "127.0.0.1:3100")
        .header(header::ORIGIN, "https://unrelated.example")
        .body(Body::empty())
        .unwrap();
    assert_eq!(server.oneshot(request).await.unwrap().status(), 403);
}

#[tokio::test]
async fn login_rotation_and_logout_revoke_server_sessions() {
    let server = fixture().await;
    let login = |password: &str| Some(json!({"username": "teacher-a", "password": password}));
    let (status, cookie, body) = request(&server, "/api/login", "", login("incorrect")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(cookie.is_empty());
    assert_eq!(body["error"], "login_required");

    let first = teacher(&server, "teacher-a").await;
    let (status, updated, _) = request(&server, "/api/login", &first, login(PASSWORD)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let second = updated.split(';').next().unwrap();
    assert_ne!(first, second);
    assert_eq!(request(&server, "/api/classes", &first, None).await.0, 401);
    assert_eq!(request(&server, "/api/classes", second, None).await.0, 200);
    let (_, cleared, _) = request(&server, "/api/logout", second, Some(json!({}))).await;
    assert!(cleared.contains("Max-Age=0"));
    assert_eq!(request(&server, "/api/classes", second, None).await.0, 401);
}

#[tokio::test]
async fn https_uses_secure_cookies_and_serves_the_local_font() {
    let origin = "https://class.example";
    let server = fixture_for(origin);
    let call = |path: &str| {
        Request::builder()
            .uri(path)
            .header(header::HOST, "class.example")
    };
    let login = call("/api/login")
        .method("POST")
        .header(header::ORIGIN, origin)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"username": "teacher-a", "password": PASSWORD}).to_string(),
        ))
        .unwrap();
    let response = server.clone().oneshot(login).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .ends_with("; Secure")
    );
    assert_eq!(
        response.headers()[header::STRICT_TRANSPORT_SECURITY],
        "max-age=31536000"
    );
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(
        response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'none'")
    );

    let font = call("/fonts/vazirmatn.woff2").body(Body::empty()).unwrap();
    let response = server.oneshot(font).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "font/woff2");
    let body = to_bytes(response.into_body(), 200_000).await.unwrap();
    assert!(body.starts_with(b"wOF2"));
}

#[tokio::test]
async fn invalid_host_missing_origin_and_overlarge_body_are_rejected() {
    let server = fixture().await;
    for (host, origin) in [
        ("unrelated.example", Some(ORIGIN)),
        ("127.0.0.1:3100", None),
    ] {
        let mut builder = Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, host);
        if let Some(origin) = origin {
            builder = builder.header(header::ORIGIN, origin);
        }
        let req = builder.body(Body::empty()).unwrap();
        assert_eq!(
            server.clone().oneshot(req).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }
    let (status, _, _) = request(
        &server,
        "/api/login",
        "",
        Some(json!({
            "username": "teacher-a", "password": "x".repeat(9000),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn local_http_requires_an_explicit_opt_in_for_wildcard_bind() {
    let bind = "0.0.0.0:3100".parse().unwrap();
    assert!(Config::new(bind, ORIGIN.into(), false).is_err());
    assert!(Config::new(bind, ORIGIN.into(), true).is_ok());
    assert!(Config::new(bind, "http://class.example".into(), true).is_err());
    assert!(Config::new(bind, "https://class.example".into(), false).is_ok());
}

#[test]
fn credential_hashes_use_distinct_salts_and_fail_closed() {
    let first = auth::hash_password(PASSWORD).unwrap();
    let second = auth::hash_password(PASSWORD).unwrap();
    assert_ne!(first, second);
    assert!(first.starts_with("$argon2id$"));
    assert!(auth::verify(PASSWORD, &first));
    assert!(!auth::verify("incorrect", &first));
    assert!(!auth::verify(PASSWORD, "invalid hash"));
}

#[test]
fn storage_enforces_teacher_ownership_and_uniqueness() {
    let db = storage::open(std::path::Path::new(":memory:")).unwrap();
    storage::add_teacher(&db, "teacher-a", "first").unwrap();
    storage::add_teacher(&db, "teacher-b", "second").unwrap();
    assert!(storage::add_teacher(&db, "teacher-a", "other").is_err());
    let (teacher, stored_hash) = storage::teacher(&db, "teacher-a").unwrap().unwrap();
    let (other, _) = storage::teacher(&db, "teacher-b").unwrap().unwrap();
    assert_eq!(stored_hash, "first");
    storage::create(&db, teacher.id, "class-a".into(), "کلاس اول".into()).unwrap();
    storage::create(&db, teacher.id, "class-b".into(), "کلاس دوم".into()).unwrap();
    assert!(storage::create(&db, other.id, "class-a".into(), "duplicate".into()).is_err());
    assert!(storage::create(&db, -1, "class-c".into(), "missing owner".into()).is_err());
    let owned = storage::classes(&db, teacher.id).unwrap();
    assert_eq!(
        owned
            .iter()
            .map(|class| class.slug.as_str())
            .collect::<Vec<_>>(),
        ["class-b", "class-a"]
    );
    assert!(storage::classes(&db, other.id).unwrap().is_empty());
}

#[tokio::test]
async fn media_sdk_negotiates_precompressed_and_identity_responses() {
    let server = fixture().await;
    for (accept, status, compressed) in [
        ("gzip, deflate, br", StatusCode::OK, true),
        ("*;q=1", StatusCode::OK, true),
        ("gzip;q=0, *", StatusCode::OK, false),
        ("gzip;q=0.2, identity", StatusCode::OK, false),
        ("br", StatusCode::OK, false),
        ("identity;q=0", StatusCode::NOT_ACCEPTABLE, false),
    ] {
        let request = Request::builder()
            .uri("/vendor/livekit-client-2.26.3.js")
            .header(header::HOST, "127.0.0.1:3100")
            .header(header::ACCEPT_ENCODING, accept)
            .body(Body::empty())
            .unwrap();
        let response = server.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), status, "{accept}");
        assert_eq!(response.headers()[header::VARY], "Accept-Encoding");
        if status != StatusCode::OK {
            continue;
        }
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/javascript; charset=utf-8"
        );
        let encoding = response
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|value| value.to_str().ok());
        assert_eq!(encoding, compressed.then_some("gzip"), "{accept}");
        let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
        if compressed {
            assert!(bytes.starts_with(&[0x1f, 0x8b]));
            assert!(bytes.len() < 250_000);
        } else {
            assert_eq!(
                bytes.as_ref(),
                include_bytes!("../web/vendor/livekit-client-2.26.3.js")
            );
        }
    }
}
