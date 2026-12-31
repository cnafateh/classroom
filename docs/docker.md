# Run Classroom with Docker

[فارسی](docker.fa.md)

The base stack runs the classroom and chat. For WebRTC, use the [LiveKit media overlay](media.md).

## First run

Install Docker with Compose v2 and run commands from the repository root. On Windows, start Docker Desktop in Linux containers mode. Copy `.env.example` to `.env` and check that the host port is free.

```sh
docker compose config --quiet
docker compose up --build -d --wait
docker compose ps
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

Type a password of 12 to 128 characters when prompted. Use 3 to 40 lowercase ASCII letters, digits or hyphens for each teacher username, and run the same command with a different username to add another teacher. For scripted provisioning, pipe one line from your secret manager to `docker compose exec -T classroom /usr/local/bin/classroom add-teacher teacher --password-stdin`. Keep credentials in the secret manager. The database stores password hashes.

## Set up the administrator

Create the first administrator on the Docker host and use the account at the regular sign-in page.

```sh
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

In the management dashboard, add staff under **Teachers** and use **Rooms** to assign a teacher, create an invitation, and choose open or password-protected guest admission. Back up the SQLite volume before upgrading a deployment from schema 1.

## Pull the published image

The [GitHub Packages image](https://github.com/users/cnafateh/packages/container/package/classroom) targets Linux amd64. In `.env` set `CLASSROOM_IMAGE=ghcr.io/cnafateh/classroom:0.4.0` and then run these commands from the repository root.

```sh
docker compose pull classroom
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

The [container publishing workflow](https://github.com/cnafateh/classroom/actions/workflows/publish-container.yml) publishes the image from a successful main-branch Checks run for the release commit. It also accepts an existing release tag through **Run workflow**.

## Load an archive

Get the image archive and checksum from [GitHub Releases](https://github.com/cnafateh/classroom/releases) or download the `classroom-linux-amd64` artifact from a successful [Checks run for main](https://github.com/cnafateh/classroom/actions/workflows/checks.yml?query=branch%3Amain). The images target Linux amd64. For another architecture, build from the Dockerfile. Verify the checksum and load the image.

```sh
sha256sum -c classroom-linux-amd64.tar.gz.sha256
docker load -i classroom-linux-amd64.tar.gz
```

In PowerShell, compare `(Get-FileHash .\classroom-linux-amd64.tar.gz -Algorithm SHA256).Hash` with the checksum file. Set `CLASSROOM_IMAGE` in `.env` to the tag shown by `docker load`, such as `classroom:0.4.0` for a release or `classroom:local` for a Checks artifact. Run `docker compose up -d --no-build --pull never --wait` from the repository root.

## Environment variables

| Variable | Example | Purpose |
| --- | --- | --- |
| `CLASSROOM_IMAGE` | `classroom:local` | Image tag to build or run. |
| `CLASSROOM_HOST_IP` | `127.0.0.1` | Host address for the published port. |
| `CLASSROOM_HOST_PORT` | `3100` | HTTP port on the Docker host. |
| `CLASSROOM_INTERNAL_PORT` | `3100` | HTTP port inside the container. Compose derives `CLASSROOM_BIND` from it. |
| `CLASSROOM_ORIGIN` | `http://127.0.0.1:3100` | Exact browser origin with no path or trailing slash. The application checks the matching Host. |
| `CLASSROOM_ALLOW_LOCAL_HTTP` | `true` | Enables loopback-origin HTTP from a container. Use `false` with HTTPS. |
| `CLASSROOM_DB` | `/data/classroom.db` | Writable SQLite path inside the named volume. Keep it under `/data`. |
| `CLASSROOM_LOG_MAX_SIZE` | `5m` | Size at which Docker rotates a log. |
| `CLASSROOM_LOG_MAX_FILES` | `3` | Number of Docker log files retained. |

## Reverse proxy and operations

For a TLS proxy on the same host, leave the published port on loopback. Set `CLASSROOM_ORIGIN=https://class.example.org` and `CLASSROOM_ALLOW_LOCAL_HTTP=false`. Forward to `http://127.0.0.1:3100`, preserving the browser's original `Host` and `Origin`. The proxy terminates HTTPS. Run `docker compose up -d --wait` to apply environment changes and open the configured public URL. Review the [security verification status](security.md) before exposing an installation.

Use `docker compose logs --tail=100 classroom` and `docker compose ps` for diagnostics. `docker compose stop classroom` stops the app. `docker compose down` removes the containers and retains the data volume. The volume stores teacher accounts and class links. For an offline backup, stop the service and save the entire volume, including any SQLite sidecar files. Test the restore on a separate deployment before updating.
