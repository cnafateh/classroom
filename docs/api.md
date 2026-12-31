# HTTP API reference

[فارسی](api.fa.md) · [System behavior](system.md) · [Architecture and data](architecture.md)

This is the current browser API. `{slug}` is the invitation identifier. The browser sends the relevant HTTP-only cookie automatically. The configured host is required on requests and POST must carry the configured `Origin`. JSON endpoints expect `Content-Type: application/json` and limit the request body to 8,192 bytes.

## Endpoints

| Request | Identity | Request body | Success |
|---|---|---|---|
| `GET /` | Any | — | `200` browser page for staff sign-in or their dashboard |
| `GET /class/{slug}` | Any | — | `200` browser shell. Class lookup happens in the API. |
| `GET /healthz` | Any | — | `204` HTTP process probe. Use a media connection check to verify SFU. |
| `POST /api/login` | Any | `{"username":"teacher-name","password":"..."}` | `204` plus `teacher` cookie scoped to `/` |
| `POST /api/logout` | Current staff cookie if present | Browser sends `{}` | `204`, invalidates the presented staff login and clears its cookie |
| `GET /api/classes` | Signed-in teacher | — | `200` array of teacher's classes, newest first. Each has `slug` and `title`. |
| `POST /api/classes` | Signed-in teacher | `{"name":"Class title"}` | `201` with `slug` and `title` |
| `GET /api/classes/{slug}` | Any. Response depends on identity. | — | `200` class view |
| `POST /api/classes/{slug}/join` | Visitor or existing guest for this class. The owner uses teacher access. | `{"name":"Display name","password":"..."}` for a password-protected class. Omit `password` for open classes. | `204` plus `guest` cookie scoped to `/api/classes/{slug}`. A valid existing guest cookie is reused. |
| `POST /api/classes/{slug}/action` | Owner or guest, depending on the action | `action`, optional `generation`, fields shown below | `204` |
| `POST /api/classes/{slug}/media` | Owner or current guest in a live lesson, with media configured | `{"generation":"..."}` | `200` with `url` and `token` for LiveKit |
| `POST /api/classes/{slug}/media/microphone` | Current guest with the speaking turn and a connected SFU identity | `{"generation":"..."}` | `204` after applying microphone-only publishing permission |

Static endpoints serving the browser include `/app.js`, `/media.js`, `/style.css`, `/fonts/vazirmatn.woff2` and the versioned LiveKit SDK under `/vendor/`.

## Administration

`GET /api/profile` returns the current staff role (`admin` or `teacher`). The following routes require an administrator session.

| Request | Input and response |
|---|---|
| `GET /api/admin/teachers` | Lists teacher IDs and usernames. |
| `POST /api/admin/teachers` | Accepts `username` and `password`. Returns `201` with the teacher ID and username. |
| `GET /api/admin/classes` | Lists `slug`, `title`, `teacher_id`, `password_required` and `live`. |
| `POST /api/admin/classes` | Accepts `name`, `teacher_id`, `password_required` and an optional `password`. A protected room requires a password on creation. Returns `201` with the managed class. |
| `POST /api/admin/classes/{slug}` | Accepts the same settings for an idle class. With `password_required: true`, omitting `password` keeps an existing room password. Setting `password_required: false` opens admission. Returns `200` with the managed class. |

Staff and room passwords have 12 to 128 characters and a limit of 512 bytes. The API returns `password_length` or `invalid_teacher` with `400`, `username_taken` or `class_is_live` with `409`, and `class_password_required` with `403` for a missing or incorrect room password. Password checks share two concurrent hashing slots. Protected admission allows up to 120 recorded password attempts per minute per process.

## Class view

| Field | Visibility and meaning |
|---|---|
| `title`, `status` | Public with the invitation. Status is `waiting`, `live` or `ended`. |
| `role` | `teacher` for the owner, `student` for the admitted guest and `visitor` otherwise. |
| `name` | The current guest's display name, or `null`. |
| `queue`, `people` | Owner-only arrays of `{id, name}`. The server omits empty arrays. |
| `speaking`, `speaker` | `speaking` indicates that the current guest has the turn. `speaker` holds the current guest ID for the owner and is `null` otherwise. |
| `password_required`, `attendee_count` | Whether guest admission requires a password and the number of guests. The count is visible to the teacher and admitted guests. |
| `hand_raised` | Whether the current guest has a pending request to speak. |
| `generation` | Active lesson identifier for the owner and admitted guests, otherwise `null`. |
| `media_enabled` | Whether Classroom has a media configuration. |
| `chat` | Array of `{name, text, teacher}` for the owner and admitted guests. Visitors receive an empty array. |

## Commands

`start` and `leave` accept an omitted or null generation. All other actions require the active generation previously returned in the class view. For example, a teacher can send `{"action":"grant","generation":"...","id":7}` to grant a turn to guest 7.

| `action` | Required role | Extra field | Preconditions or effect |
|---|---|---|---|
| `start` | Owner | — | Starts a new generation if idle. Repeating while live leaves the active generation in place. |
| `end` | Owner | — | Ends the active generation and clears lesson state and membership. |
| `raise` | Guest | — | Adds the guest to the queue once, unless already speaking. |
| `lower` | Guest | — | Withdraws the guest's pending request. |
| `leave` | Guest | — | Leaves the active lesson or waiting room and revokes membership. |
| `grant` | Owner | `id` unsigned guest ID | Chooses a queued guest when the floor is free. Re-granting the current speaker succeeds. |
| `revoke` | Owner | — | Clears the current turn. Updates the SFU when needed. |
| `remove` | Owner | `id` unsigned guest ID | Removes a guest from the active lesson and from the SFU when applicable. |
| `message` | Owner or admitted guest | `text` | Adds a validated text message to the active chat. |

Media errors and the microphone grant are separate from transport metrics. The guest enters LiveKit as a subscriber, including after a new ticket is issued. Classroom sets microphone publication permission through the SFU API. The browser separately requests capture permission.

## Errors

Application errors use `{"error":"code"}`. Framework rejections for malformed JSON, unsupported content type or oversized bodies can use the framework's own response format.

| HTTP status | Application codes and cases |
|---|---|
| `400` | `invalid_input` for invalid text or input. |
| `401` | `login_required` for missing teacher authentication, invalid credentials or an unauthenticated room action. |
| `403` | `forbidden` for host or origin mismatch, role violations or media membership violations. |
| `404` | `not_found` for a missing class, `media_disabled` when media is unconfigured. |
| `409` | `room_full`, `not_started`, `room_changed` for a stale generation or invalid room transition, or `media_not_connected` when a guest has the turn but no SFU identity is present. |
| `429` | `try_later` for login admission limits, guest storage limits or the saved-class cap. |
| `500` | `internal` for unexpected application errors. |
| `503` | `media_unavailable` for a failed SFU operation or ticket issue. |

Login checks are bounded to two concurrent password verifications and up to 30 recorded attempts per 60 seconds per process. The application caps in-process teacher logins at 1,024 at login admission and guest memberships at 4,096. See [HTTP handlers](../src/web.rs), [media handlers](../src/web_media.rs) and [test coverage](../src/web_tests.rs).
