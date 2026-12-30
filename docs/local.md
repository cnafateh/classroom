# Run and test without Docker

[فارسی](local.fa.md) · [Docker installation](docker.md)

Install Rust 1.101.0 and Cargo. Linux needs a C compiler and linker to build bundled SQLite. On Windows x64, use Rust's `x86_64-pc-windows-gnu` target and put MinGW-w64 binutils on PATH. Prepare SQLite in PowerShell 7.4 or later. [MinGW-w64 binutils](https://packages.msys2.org/packages/mingw-w64-x86_64-binutils) · [SQLite for Windows](https://sqlite.org/download.html)

```powershell
.\bench\setup-sqlite-windows.ps1
```

From the repository root, test, provision a teacher and start the server. The password prompt hides what you type.

```sh
cargo test --locked
cargo run --locked -- add-teacher teacher
cargo run --locked -- serve
```

| Environment variable | Default | Purpose |
|---|---|---|
| `CLASSROOM_DB` | `classroom.db` | SQLite file path. |
| `CLASSROOM_BIND` | `127.0.0.1:3100` | Server bind address and port. |
| `CLASSROOM_ORIGIN` | `http://127.0.0.1:3100` | Exact browser origin and host. |
| `CLASSROOM_ALLOW_LOCAL_HTTP` | `false` | Opt-in for loopback-origin HTTP on a wildcard bind. |

## Check both roles

1. Open the [local home page](http://127.0.0.1:3100/), sign in as the teacher, create a class and copy the invitation link.
2. Open the link in a private window and enter a guest name. The page shows the waiting state.
3. Start the session as the teacher and watch the guest page update. Request a turn as the guest, grant and revoke it as the teacher, and send a chat message from each side.
4. End the session for everyone. The link remains reusable. Teacher accounts and classes are persisted. Active logins, chat and turns reset on restart.

In the base app, speaking turns change classroom state. The [media guide](media.md) covers a local test with LiveKit for actual microphone, camera and screen tracks. See the [security verification status](security.md) before exposing the service and the [benchmark methodology](../bench/README.md) for local measurements.

## Back up the local database

Stop the service. Copy the SQLite database and its matching WAL and SHM files if present. Test opening the backup with the same app version on a separate installation.
