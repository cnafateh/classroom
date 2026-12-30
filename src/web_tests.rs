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
    let db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let password = auth::hash_password(PASSWORD).unwrap();
    storage::add_teacher(&db, "teacher-a", &password).unwrap();
    storage::add_teacher(&db, "teacher-b", &password).unwrap();
    let config = Config::new("127.0.0.1:3100".parse().unwrap(), ORIGIN.into(), false).unwrap();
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
