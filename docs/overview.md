# Product and implementation plan

[فارسی](overview.fa.md)

Classroom is the working name of an open-source application for small classes hosted on one modest server. The initial scenario is a two-hour class for one teacher and up to 19 guests. The teacher signs in. Students join from a browser with a display name. The operator needs documented installation, maintenance, health checks and recovery.

For the implemented behavior and permission matrix, see the [system reference](system.md).

## User experience

| Role | Main journey | Exceptions to cover |
|---|---|---|
| Student | Open link, read class title and state, enter name, wait or join | Bad link, full room, denied mic, dropped network, reconnect, session end |
| Teacher | Sign in, create a class, copy link, explicitly start, present, moderate, end | Brief disconnect, failed screen share, concurrent requests, disruptive guest |
| Operator | Install, provision teachers, check health and capacity, back up and restore | Certificate or UDP errors, media failure, failed upgrade, database recovery |

Let guests validate a name in place and join as listeners without device permissions. For open classes, update the waiting page when the teacher starts. Provide an audio-only option on weak networks and a sound activation control when autoplay is blocked. Separate granting the floor from switching on the guest mic. Make temporary teacher departure separate from ending for everyone. Report web, database and media health individually and redact secrets from troubleshooting output.

Support keyboard focus and screen readers along the entry, question and moderation paths. Pair color with text status, test mobile layouts, and test Persian RTL and future English LTR. Full accessibility conformance requires independent evaluation. [WCAG 2.2](https://www.w3.org/TR/WCAG22/)

Google Meet and Teams document browser guest entry and device preview. That informs a single guest form that can eventually include equipment testing. BigBlueButton separates presenter and viewer jobs, which informs placing the presentation at the center and the teacher's queue beside moderation controls. Zoom separates waiting from session controls. Classroom uses a wait-for-teacher state and automatic access after the start of an open class. [Google Meet](https://support.google.com/meet/answer/9303069?hl=en) · [Teams](https://support.microsoft.com/en-us/teams/meetings/join-a-meeting-without-an-account-in-microsoft-teams) · [BigBlueButton](https://docs.bigbluebutton.org/development/design/) · [Zoom](https://support.zoom.com/hc/en/article?id=zm_kb&sysparm_article=KB0063329)

Evaluate the UX with at least three teachers, five students and two operators. Measure completion time, mistakes and where participants ask for help across join, present, turn-taking, reconnect and fresh install tasks.

## Feature scope

| Delivery | Feature and acceptance |
|---|---|
| First usable release | Install on one host. Provision a teacher. Check service health using the runbook. |
| First usable release | Create a titled class and reuse the invite. Each start creates a fresh lesson generation. |
| First usable release | Require a guest name. Show pre-start waiting and admit the same guest after start. |
| First usable release | Limit start and end to the assigned teacher. Keep identically named guests independent. |
| First usable release | Receive teacher audio and screen sharing in a second browser. Offer an audio-only mode. |
| First usable release | Offer session chat and a question queue. Deduplicate requests and let the guest decide when to unmute after a grant. |
| First usable release | Let the teacher revoke a turn, remove a guest and end for everyone. |
| First usable release | Restore identity after a brief disconnect. Display a useful message when full. |
| First usable release | Restore teachers and classes onto a fresh install and repeat the documented upgrade. |
| After first-release testing | Evaluate teacher video, scheduling, attendance and further accessibility work based on observed needs. |
| Later candidates | Recording, transcription, breakouts, whiteboards, course sales, native mobile apps and multi-server support. |

Chat is scoped to the current session. Any future formal attendance feature needs its own identity and data-retention design.

## Architecture

```mermaid
flowchart LR
    Browser["Student and teacher browser"] -->|"HTTPS and control connection"| Proxy["TLS proxy"]
    Proxy --> App["Rust and Axum"]
    App --> DB["Local SQLite"]
    App -->|"Room lifecycle and publisher policy"| Media["SFU on the same host"]
    Browser <-->|"WebRTC and UDP"| Media
```

- Use a Rust 2024 policy core, Axum and Tokio for HTTP, and SQLite for durable accounts and class metadata. The current browser uses static HTML, CSS and JavaScript and polls state. Evaluate TypeScript or Svelte if interface complexity justifies the build step. [Rust 2024](https://doc.rust-lang.org/stable/edition-guide/rust-2024/) · [Axum](https://docs.rs/axum/latest/axum/) · [SQLite WAL](https://www.sqlite.org/wal.html) · [Svelte TypeScript](https://svelte.dev/docs/svelte/typescript)
- Build a small adapter around the SFU for room lifecycle, short-lived room-specific publishing grants and participant removal. Test revocation and disconnects at the media boundary. On Linux test HTTPS and WebRTC UDP separately, including mobile networks and networks that need TURN. [SFU design](https://docs.livekit.io/reference/internals/livekit-sfu/) · [Token grants](https://docs.livekit.io/frontends/reference/tokens-grants/) · [Media ports](https://docs.livekit.io/transport/self-hosting/ports-firewall/)

| Candidate | Evaluation |
|---|---|
| Jitsi Videobridge | Existing deployment baseline. Repeat tests under the same Linux conditions. |
| LiveKit | Reference tested at 20 connections. Measure full installation cost and two-hour stability. |
| mediasoup Rust API | Compare browser integration, operations and the cost of its C++ media worker. |
| Rust media engines | Compare webrtc-rs/sfu and str0m against the reference with two browsers, then 20 connections. Record memory, reconnect, loss, sharing and maintenance. |

Select the media engine from reproducible observations and keep WebRTC interoperability. [Jitsi Videobridge](https://github.com/jitsi/jitsi-videobridge) · [LiveKit benchmarks](https://docs.livekit.io/transport/self-hosting/benchmark/) · [mediasoup](https://mediasoup.org/documentation/v3/scalability/) · [webrtc-rs/sfu](https://github.com/webrtc-rs/sfu) · [str0m](https://github.com/algesten/str0m)

## Resource budget

The provisional target is 256 MiB for the app and media services during a 20-person test. A full Linux installation on 1 GiB and 1–2 vCPUs is a hypothesis. Include OS, TLS proxy, database and TURN in the whole-host measurement. Separate Windows loopback measurements for the LiveKit process sampled a 95.5 MiB peak working set with one publisher and 135.7 MiB with four. [Method and raw measurements](../bench/README.md)

Test idle, 20-person audio, teacher audio with screen share, multiple publishers, concurrent join, disconnect/reconnect and a two-hour run. Capture memory, CPU, ingress and egress, time to join and reconnect, loss, jitter and video stalls. Adjust subscribed streams and quality to the role and connection. Avoid server-side transcoding and profile actual bottlenecks. A 1.5 Mbps presentation to 19 viewers alone requires about 28.5 Mbps before audio and overhead. Report measured requirements when releasing. [WebRTC Stats](https://www.w3.org/TR/webrtc-stats/)

## Delivery order

| Stage | Evidence |
|---|---|
| 0. Definition | Role journeys, priority features and acceptance scenarios for 20 people. |
| 1. Prototype UX | Observe users joining, waiting, presenting and taking a turn using sample data. |
| 2. Two-person class | One authenticated teacher, one named guest and audible teacher audio in a second browser. |
| 3. Minimum usable release | Screen share, text and spoken questions, moderation and reconnect on phone and desktop. |
| 4. Single-host tests | Compare engines under equal conditions, run a 20-person class for two hours, and publish test inputs and outputs. |
| 5. Trial release | Public tagged version with repeatable setup, dependency notices, bilingual documentation and verified recovery. |

**Current status** Teacher sign-in, persistent teacher and class data, guest access, waiting, lifecycle, chat, turn-taking and a Docker image are implemented. An optional LiveKit setup adds microphone, camera, screen sharing and a two-browser WebRTC verification. See the [media guide](media.md). [Local role walkthrough](local.md) · [Docker setup](docker.md)
