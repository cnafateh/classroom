# Classroom media package for Linux amd64

[فارسی](INSTALL.fa.md)

Docker Engine and Compose v2 with support for the !reset merge tag are required. This package contains both Linux amd64 images. Classroom and LiveKit run using Linux host networking.

Before unpacking, run this from the download directory.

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
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

Open http://127.0.0.1:3100/ on the Docker host. Create a class as the teacher, open the invitation link in a private window, enter a guest name, then start the class and try the microphone, camera and share controls. The ports and browser origin are configured in .env. After opening a new shell, export COMPOSE_FILE again before using docker compose for this package.

The preview defaults to local testing. Follow the media deployment guide for HTTPS, WSS and reachable ICE ports before testing from other devices. [Deployment guide](https://github.com/cnafateh/classroom/blob/main/docs/media.md)
