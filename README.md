# Classroom

[فارسی](README.fa.md) · [Build and test status](https://github.com/cnafateh/classroom/actions/workflows/checks.yml)

Classroom is a Persian-first, open-source prototype for running small online classes on one server. The Rust service stores teacher accounts and class links in SQLite. Students join from a browser with a display name.

[MVP readiness](docs/mvp.md) · [Pull the Classroom image](https://github.com/users/cnafateh/packages/container/package/classroom) · [Download the offline media bundle](https://github.com/cnafateh/classroom/releases)

[System behavior and roles](docs/system.md) · [Architecture and data model](docs/architecture.md) · [HTTP API](docs/api.md)

## Start with Docker

Copy the environment template to `.env` (`cp .env.example .env` on Linux or `Copy-Item .env.example .env` in PowerShell). Choose a free host port and matching origin if port 3100 is in use. Then run these commands from the repository root.

```sh
docker compose up --build -d --wait
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

Open [http://127.0.0.1:3100/](http://127.0.0.1:3100/), sign in, and create a class. Open its invitation link in a private window to join as a guest. The guest waits on that page until the teacher starts the session.

[Docker configuration, image download and operations](docs/docker.md) · [Run without Docker](docs/local.md) · [Enable audio, video and sharing](docs/media.md)

## Current features

- A reusable link and one authenticated teacher per class.
- Guest entry with a display name and a limit of 20 participants, including the teacher.
- Session chat, a speaking queue, and controls for ending a turn, removing a guest and ending the session.
- A responsive Persian interface with the bundled Vazirmatn font.

The optional LiveKit setup enables teacher audio, camera and screen sharing. Listening guests can publish microphone audio after the teacher grants a turn. Accounts and class links survive a restart. Active logins, participants and chat are held in memory and reset on restart.

## Develop and contribute

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[Contributing](CONTRIBUTING.md) · [Product brief](docs/overview.md) · [Development prompt](docs/PROJECT-PROMPT.md) · [Security controls](docs/security.md) · [Reference measurements](bench/README.md)

Classroom is licensed under [Apache-2.0](LICENSE). The bundled font has a [separate license](THIRD_PARTY_NOTICES.md). Report vulnerabilities via the [security policy](SECURITY.md).
