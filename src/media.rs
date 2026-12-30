use std::{
    collections::HashMap,
    net::SocketAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Body,
    http::{Request, StatusCode, Uri, header, uri::Authority},
};
use classroom_core::MAX_PARTICIPANTS;
use hmac::{Hmac, Mac};
use hyper_util::rt::TokioIo;
use jwt::SignWithKey;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::Sha256;
use tokio::{net::TcpStream, time::timeout};

pub struct MediaService {
    browser_url: String,
    browser_http: String,
    api: Authority,
    key: String,
    signing_key: Hmac<Sha256>,
}

#[derive(Serialize)]
pub struct MediaTicket<'a> {
    url: &'a str,
    token: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MediaError {
    Absent,
    Unavailable,
}

impl MediaService {
    pub fn from_env(secure: bool) -> Result<Option<Self>, Box<dyn std::error::Error>> {
        let browser_url = match std::env::var("CLASSROOM_MEDIA_WS_URL") {
            Ok(value) => value,
            Err(std::env::VarError::NotPresent) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if browser_url.is_empty() {
            return Ok(None);
        }
        let api_url = std::env::var("CLASSROOM_MEDIA_API_URL")?;
        let key = std::env::var("CLASSROOM_MEDIA_KEY")?;
        let key_file = std::fs::File::open(std::env::var("CLASSROOM_MEDIA_KEY_FILE")?)?;
        let keys: HashMap<String, String> = serde_json::from_reader(key_file)?;
        let secret = keys
            .get(&key)
            .ok_or("Media key is missing from the key file")?;
        Self::new(&api_url, &browser_url, &key, secret, secure).map(Some)
    }

    fn new(
        api_url: &str,
        browser_url: &str,
        key: &str,
        secret: &str,
        secure: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (scheme, authority) = origin(browser_url)?;
        let browser_http = match scheme {
            "wss" => format!("https://{authority}"),
            "ws" if !secure
                && authority
                    .parse::<SocketAddr>()
                    .is_ok_and(|addr| addr.ip().is_loopback() && addr.port() != 0) =>
            {
                format!("http://{authority}")
            }
            _ => {
                return Err("Use WSS for media or WS on a numeric loopback with local HTTP".into());
            }
        };
        let (scheme, api) = origin(api_url)?;
        if scheme != "http" {
            return Err("The LiveKit API URL must be HTTP on the private service network".into());
        }
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
            || secret.len() < 32
            || !secret.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(
                "Use a LiveKit key and a secret of at least 32 printable characters".into(),
            );
        }
        Ok(Self {
            browser_url: browser_url.into(),
            browser_http,
            api: api.parse()?,
            key: key.into(),
            signing_key: Hmac::new_from_slice(secret.as_bytes())
                .map_err(|_| "Invalid media key")?,
        })
    }

    pub fn connect_origins(&self) -> (&str, &str) {
        (&self.browser_url, &self.browser_http)
    }

    fn sign(&self, identity: &str, grant: Value) -> Result<String, jwt::Error> {
        let now = epoch().as_secs();
        json!({
            "iss": self.key,
            "sub": identity,
            "nbf": now.saturating_sub(1),
            "exp": now + 45,
            "video": grant,
        })
        .sign_with_key(&self.signing_key)
    }

    pub fn ticket(
        &self,
        room: &str,
        identity: &str,
        presenter: bool,
    ) -> Result<MediaTicket<'_>, jwt::Error> {
        let sources: &[&str] = if presenter {
            &["microphone", "camera", "screen_share"]
        } else {
            &[]
        };
        Ok(MediaTicket {
            url: &self.browser_url,
            token: self.sign(
                identity,
                json!({
                    "roomJoin": true,
                    "room": room,
                    "canPublish": presenter,
                    "canPublishSources": sources,
                    "canPublishData": false,
                    "canSubscribe": true,
                    "canUpdateOwnMetadata": false,
                }),
            )?,
        })
    }

    // This small client operates only on the local LiveKit administrative
    // listener. Browser signaling and all media use the official JS SDK.
    async fn api_call(&self, method: &str, grant: Value, body: Value) -> Result<(), MediaError> {
        let result = timeout(Duration::from_secs(3), async {
            let token = self.sign("classroom-service", grant).ok()?;
            let authority = &self.api;
            let socket = TcpStream::connect((
                authority.host().trim_matches(['[', ']']),
                authority.port_u16().unwrap_or(80),
            ))
            .await
            .ok()?;
            let (mut client, connection) =
                hyper::client::conn::http1::handshake(TokioIo::new(socket))
                    .await
                    .ok()?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            let request = Request::post(format!("/twirp/livekit.RoomService/{method}"))
                .header(header::HOST, authority.as_str())
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONNECTION, "close")
                .body(Body::from(body.to_string()))
                .ok()?;
            client
                .send_request(request)
                .await
                .ok()
                .map(|response| response.status())
        })
        .await;
        match result {
            Ok(Some(status)) if status.is_success() => Ok(()),
            Ok(Some(StatusCode::NOT_FOUND)) => Err(MediaError::Absent),
            _ => Err(MediaError::Unavailable),
        }
    }

    pub async fn open(&self, room: &str) -> Result<(), MediaError> {
        self.api_call("CreateRoom", json!({"roomCreate": true}), json!({
            "name": room, "emptyTimeout": 90, "departureTimeout": 30, "maxParticipants": MAX_PARTICIPANTS,
        })).await
    }

    pub async fn close(&self, room: &str) -> Result<(), MediaError> {
        absent_is_ok(
            self.api_call(
                "DeleteRoom",
                json!({"roomCreate": true}),
                json!({"room": room}),
            )
            .await,
        )
    }

    pub async fn remove(&self, room: &str, identity: &str) -> Result<(), MediaError> {
        absent_is_ok(
            self.api_call(
                "RemoveParticipant",
                admin(room),
                json!({
                    "room": room, "identity": identity, "revokeTokenTs": epoch().as_millis() as u64,
                }),
            )
            .await,
        )
    }

    pub async fn microphone(
        &self,
        room: &str,
        identity: &str,
        enabled: bool,
    ) -> Result<(), MediaError> {
        let sources: &[&str] = if enabled { &["MICROPHONE"] } else { &[] };
        let response = self.api_call("UpdateParticipant", admin(room), json!({
            "room": room, "identity": identity,
            "permission": {
                "canSubscribe": true, "canPublish": enabled, "canPublishData": false, "canPublishSources": sources,
            },
        })).await;
        if enabled {
            response
        } else {
            absent_is_ok(response)
        }
    }

    pub async fn present(&self, room: &str, identity: &str) -> Result<bool, MediaError> {
        match self
            .api_call(
                "GetParticipant",
                admin(room),
                json!({"room": room, "identity": identity}),
            )
            .await
        {
            Ok(()) => Ok(true),
            Err(MediaError::Absent) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

fn epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn admin(room: &str) -> Value {
    json!({"roomAdmin": true, "room": room})
}

fn origin(url: &str) -> Result<(&str, &str), Box<dyn std::error::Error>> {
    let uri: Uri = url.parse()?;
    let (scheme, authority) = url
        .split_once("://")
        .ok_or("Expected a media service origin")?;
    let host = uri.authority().ok_or("Expected a host in media origin")?;
    if host.as_str() != authority
        || uri.scheme_str() != Some(scheme)
        || !authority
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-.[]:".contains(&byte))
    {
        return Err("Media origins cannot contain credentials, paths or query strings".into());
    }
    Ok((scheme, authority))
}

fn absent_is_ok(result: Result<(), MediaError>) -> Result<(), MediaError> {
    match result {
        Err(MediaError::Absent) => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use jwt::VerifyWithKey;
    use serde_json::Value;

    use super::MediaService;

    #[test]
    fn tickets_bind_identity_and_initial_permissions_to_one_room() {
        let media = MediaService::new(
            "http://127.0.0.1:17880",
            "ws://127.0.0.1:17880",
            "test-api-key",
            "temporary-test-secret-with-more-than-32-characters",
            false,
        )
        .unwrap();
        let guest: Value = media
            .ticket("lesson-a", "guest-5", false)
            .unwrap()
            .token
            .as_str()
            .verify_with_key(&media.signing_key)
            .unwrap();
        assert_eq!(guest["sub"], "guest-5");
        assert_eq!(guest["video"]["room"], "lesson-a");
        assert_eq!(guest["video"]["roomJoin"], true);
        assert_eq!(guest["video"]["canSubscribe"], true);
        assert!(guest["video"].get("roomAdmin").is_none());
        assert_eq!(guest["video"]["canPublish"], false);
        assert_eq!(guest["video"]["canPublishData"], false);
        assert_eq!(
            guest["exp"].as_u64().unwrap() - guest["nbf"].as_u64().unwrap(),
            46
        );
        let teacher: Value = media
            .ticket("lesson-a", "teacher", true)
            .unwrap()
            .token
            .as_str()
            .verify_with_key(&media.signing_key)
            .unwrap();
        assert_eq!(
            teacher["video"]["canPublishSources"],
            serde_json::json!(["microphone", "camera", "screen_share"])
        );
        assert_eq!(teacher["video"]["canPublishData"], false);
    }

    #[test]
    fn public_signaling_requires_wss_and_origins_cannot_change_csp() {
        let key = "test-api-key";
        let secret = "temporary-test-secret-with-more-than-32-characters";
        for (url, secure) in [
            ("ws://127.0.0.1:17880", true),
            ("ws://media.example", false),
            ("wss://media.example/path", true),
            ("wss://host@media.example", true),
            ("wss://media.example;anything", true),
        ] {
            assert!(MediaService::new("http://livekit:7880", url, key, secret, secure).is_err());
        }
        assert!(
            MediaService::new(
                "http://livekit:7880",
                "wss://media.example",
                key,
                secret,
                true
            )
            .is_ok()
        );
    }
}
