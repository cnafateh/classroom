# Architecture and data model

[فارسی](architecture.fa.md) · [System behavior](system.md) · [HTTP API](api.md)

## Runtime architecture

```mermaid
flowchart LR
    B["Teacher and guest browsers"] -->|"HTTPS and JSON"| P["TLS reverse proxy"]
    P -->|"HTTP app upstream"| A["Classroom · Rust / Axum"]
    A -->|"SQLite connection"| DB[("Teacher and class records")]
    A --- R["In-process lesson state and sessions"]
    B -->|"WSS signaling"| P
    P -->|"LiveKit signal upstream"| S["LiveKit SFU"]
    A -->|"Private RoomService HTTP API"| S
    B <-->|"WebRTC over the reachable ICE path"| S
    O["Server operator"] -->|"CLI account provisioning"| DB
```

The diagram shows the HTTPS arrangement. For local development, Chromium and the app can connect directly on loopback. The current deployment uses one Classroom process and, when enabled, a separate LiveKit process. Browser assets are embedded in the Rust binary. HTTP polling carries application state and chat. Browsers publish and receive audio and video over WebRTC with LiveKit forwarding the media.

| Component | Responsibilities and source |
|---|---|
| Browser UI | Login and class views, polling, forms, chat and role-specific controls. [App](../web/app.js) · [HTML](../web/index.html) |
| Browser media | Lazy SDK load, track publication and subscriptions, playback, retry and audio-only mode. The versioned SDK has a precompressed gzip variant. [Media adapter](../web/media.js) |
| Classroom HTTP | Cookie authentication, request checks, ownership, SQLite queries, public state projections and mutations. [HTTP routes](../src/web.rs) · [Authentication](../src/auth.rs) |
| Domain policy | Capacity, membership, active lesson, speaking queue and publication roles. [Room model](../src/lib.rs) |
| Media control | Authorizes current membership and generation. Creates or closes SFU rooms, updates microphones, removes participants and checks presence. [Media authorization](../src/web_media.rs) · [RoomService client](../src/media.rs) |
| Operator boundary | CLI provisioning, process startup and HTTP health probe. [CLI](../src/main.rs) · [Docker base](docker.md) · [Media deployment](media.md) |

## Durable SQLite model

```mermaid
erDiagram
    TEACHERS ||--o{ CLASSES : owns
    TEACHERS {
        INTEGER id PK
        TEXT username UK
        TEXT password_hash
        INTEGER is_admin
    }
    CLASSES {
        INTEGER id PK
        INTEGER teacher_id FK
        TEXT slug UK
        TEXT title
        TEXT password_hash
    }
```

| Table | Fields and constraints |
|---|---|
| `teachers` | `id` integer primary key. `username` unique and non-null. `password_hash` non-null Argon2id PHC string with salt and parameters. `is_admin` is a checked 0/1 role flag, defaulting to 0. |
| `classes` | `id` integer primary key. `teacher_id` non-null foreign key to `teachers.id`. `slug` unique, non-null, 16 random bytes represented as 32 hex characters. `title` non-null text. `classes_teacher` indexes the owner foreign key. `password_hash` is a nullable Argon2id hash for the shared room password. |

Both tables are `STRICT`. `storage::open` enables foreign-key enforcement and WAL with a three-second busy timeout. Initialization and migration run in a transaction. Schema 2 adds the administrator role flag and nullable class password while preserving existing accounts and invitations. Schema versions above 2 are rejected. Queries bind parameters. The administrator API exposes teacher IDs for assignment. Password hashes stay server-side. [Schema and storage queries](../src/storage.rs)

The native default database is `classroom.db`. With Compose, `/data/classroom.db` is on the named data volume. A backup covers the SQLite database and applicable WAL files. [Backup guidance](docker.md)

## In-memory data model

| Model | Key fields | Lifecycle |
|---|---|---|
| Staff login | Random 32-byte hex cookie token → staff ID, role and expiry | Eight hours from login. Logging in again replaces the token presented by that browser. Logout invalidates the current token. |
| Guest membership | Random 32-byte hex cookie token → guest counter ID, class ID, inactivity deadline, media flag. Display name belongs to the room's guest map. | Cookie path is scoped to the class API. Browser cookie lifetime is eight hours. The server starts a 90-second inactivity window and refreshes it on eligible class requests. Leave, removal and session end delete memberships. |
| `LiveRoom` / `Room` | Class ID, owner ID, active `SessionId`, random API generation, ever-started flag, media-opened flag, guest map, speaking queue, optional current speaker and chat deque | A class can reserve guests before start. Every fresh live lesson gets a new generation. Ending clears transient lesson data and retains the ended state for that process lifetime. |
| `SessionId` | Internal pair of room ID and monotonic generation counter | Enforces active-session policy in the domain core. The API uses a separate random 32-character hex generation. |
| `Message` | `name`, `text`, `teacher` boolean | Up to 40 entries per live lesson. Removed on lesson end or process restart. |
| SFU ticket and room | `url`, signed short-lived `token`, room name `classroom-{generation}`, participant identity `teacher` or `guest-{id}` | Ticket issue and expiry are 45 seconds apart. The app opens the SFU room on ticket issuance and deletes it on end. Media transport state resides in LiveKit. |

A 15-second background cycle checks up to 16 expired media memberships per pass. A guest still present at the SFU keeps the seat. If LiveKit reports the guest absent and no recent request renewed the deadline, the application can release it. A restart clears application logins and runtime lesson state, including the ended marker. The saved classes and teacher accounts remain. Restart both services together to clear a lesson left in LiveKit after an interrupted stop.

## Authorization and failure boundaries

- The app checks the configured host on HTTP requests and the exact configured `Origin` on POST. HTTP origins are limited to the local development profile. Cookies use `HttpOnly` and `SameSite=Strict`, with `Secure` under HTTPS. The app sends a self-scoped CSP with configured media connectivity origins and uses `no-store` for dynamic responses.
- Axum handles requests on a two-worker Tokio runtime. One process-level mutex protects SQLite access and application state. A separate async mutex serializes media ticket, microphone and moderation operations across the service. SFU calls use a three-second timeout and run outside the SQLite/state mutex.
- The app validates class ownership, guest membership, active generation and domain state independently of browser controls. LiveKit receives only scoped grants from the app. All initial guest tickets are listen-only even for a guest with a speaking turn. The SFU is promoted to microphone-only publication permission on the guest's explicit request. Chat uses the application HTTP API.
- Ending a lesson, revoking a turn, removing a guest or leaving can require a corresponding RoomService operation. When needed, the SFU mutation runs before the local transition. A service failure returns `media_unavailable` so the operation can be retried. Supported absent-room or absent-participant cases are treated as benign for cleanup.
- The LiveKit key file is a private JSON map of key identifiers to secrets. Browser tickets carry room and publication grants. The administrative RoomService listener stays on the private upstream. [Security verification](security.md)

[Release packaging](docker.md) · [Capacity and benchmark boundary](../bench/README.md)
