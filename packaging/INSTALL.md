# Classroom media package for Linux amd64

[فارسی](INSTALL.fa.md)

The archive contains prebuilt Linux amd64 images for Classroom and LiveKit, the Compose files and an environment template. Use Docker Compose 2.24.4 or newer. On Windows, start Docker Desktop with its WSL 2 backend and Linux containers.

## Windows with Docker Desktop

Run from the download directory in PowerShell 7. The web and signaling ports use loopback. The WebRTC ports use the host's private WSL adapter.

```powershell
$bundle = 'classroom-media-linux-amd64.tar.gz'
$expected = (Get-Content "$bundle.sha256" -Raw).Split(' ')[0]
if ((Get-FileHash $bundle -Algorithm SHA256).Hash -ne $expected) { throw 'Checksum mismatch' }
tar -xzf $bundle
Set-Location classroom-media-linux-amd64
Copy-Item .env.example .env
$bridgeIp = Get-NetIPAddress -AddressFamily IPv4 |
  Where-Object { $_.InterfaceAlias -like 'vEthernet (WSL*' -and $_.AddressState -eq 'Preferred' } |
  Select-Object -First 1 -ExpandProperty IPAddress
if (!$bridgeIp) { throw 'Start Docker Desktop with its WSL 2 backend and check the WSL adapter' }
Add-Content .env "LIVEKIT_BRIDGE_HOST_IP=$bridgeIp"
$key = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32)).ToLowerInvariant()
@{classroom = $key} | ConvertTo-Json -Compress | Set-Content -Encoding utf8 .env.livekit-keys.json
docker image load -i images.tar.gz
$env:COMPOSE_FILE = 'compose.yml;compose.media.yml;compose.package.yml;compose.bridge.yml'
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

## Linux amd64

Run from the download directory. The default media overlay uses Linux host networking.

```sh
sha256sum -c classroom-media-linux-amd64.tar.gz.sha256
tar -xzf classroom-media-linux-amd64.tar.gz
cd classroom-media-linux-amd64
```

For a fresh installation, copy the settings file and generate a key file readable by the two nonroot containers. Keep the generated key file when restarting normally.

```sh
cp .env.example .env
umask 077
printf '{"classroom":"%s"}\n' "$(openssl rand -hex 32)" > .env.livekit-keys.json
sudo chown 65532:65532 .env.livekit-keys.json
docker image load -i images.tar.gz
export COMPOSE_FILE=compose.yml:compose.media.yml:compose.package.yml
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

## Test and stop

Open `http://127.0.0.1:3100/` on the Docker host. Sign in as the administrator, add a teacher account under **Teachers**, then create a room under **Rooms** and assign that teacher. Choose open admission or set a shared room password. Sign in as the teacher, open the assigned room, and use the invitation in a private window to join as a guest. Start the session as the teacher, then test the microphone, camera and screen share.

Before upgrading an existing deployment, back up its SQLite volume. This version migrates the database on startup and keeps existing teachers and invitations. See the [backup and administration guide](https://github.com/cnafateh/classroom/blob/main/docs/docker.md).

The web port is `CLASSROOM_HOST_PORT`. If you change it, update `CLASSROOM_ORIGIN` too. If you change `LIVEKIT_HTTP_PORT`, update `CLASSROOM_MEDIA_WS_URL` too. Set `COMPOSE_FILE` again in new shells. Use `docker compose down` to stop the stack and keep the named data volume.

The preview defaults to local testing. Follow the media deployment guide for HTTPS, WSS and reachable ICE ports before testing from other devices. [Deployment guide](https://github.com/cnafateh/classroom/blob/main/docs/media.md)
