# Audio, video and screen sharing

[فارسی](media.fa.md) · [Base Docker setup](docker.md)

Classroom authorizes the teacher and guests. A separate LiveKit SFU forwards WebRTC tracks. Each lesson has its own randomly named media room with a cap of 20 participants, including the teacher. The teacher can share a microphone, a camera and a screen. Guests receive media and can use a microphone after the teacher grants a turn. Screen sharing carries video from the selected window, tab or screen. The microphone is the source of the teacher's voice.

## Two-device walkthrough

1. Start the media-enabled installation below. Sign in as a teacher, create a class, and open its link in a private browser window or on a second device that can reach the configured classroom URL.
2. Enter a guest name. The guest waits without a media connection. Start the lesson as the teacher. Wait for the connection status on both screens.
3. Turn on the teacher microphone and camera. If the guest browser blocks autoplay, press the sound playback button. Use headphones when two physical devices are in the same room.
4. Choose **Share screen** and pick a tab, window or display in the browser. Use a desktop browser with screen capture support. Guests can choose audio-only to stop receiving camera and screen video.
5. Request a turn as the guest, grant it as the teacher, then turn on the guest microphone as the guest. Ending the turn calls LiveKit to stop guest publishing. Ending the lesson closes its media room.

The sender camera defaults to a 640 × 360 capture target at 20 fps and a 350 kbit/s video target. The screen defaults to 1280 × 720 at 12 fps, with one layer and a 900 kbit/s video target. The browser uses adaptive video subscriptions and LiveKit dynacast. The SDK loads when a lesson goes live. These are encoding targets. The SFU's aggregate traffic and memory depend on the number of viewers and their network conditions. [Adaptive stream and dynacast](https://docs.livekit.io/reference/client-sdk-js/interfaces/RoomOptions.html)

## Install the prebuilt Linux amd64 package

Download the media bundle and checksum from [GitHub Releases](https://github.com/cnafateh/classroom/releases). The bundle includes both images, Compose, the environment template and bilingual instructions for Linux and local testing with Docker Desktop. See the [package install guide](../packaging/INSTALL.md).

## Build from source on one Linux host

Copy `.env.example` entries into your local `.env` and pick free ports. Create the JSON API key map. Use a private file readable by UID 65532 in both containers.

```sh
umask 077
printf '{"classroom":"%s"}\n' "$(openssl rand -hex 32)" > .env.livekit-keys.json
sudo chown 65532:65532 .env.livekit-keys.json
docker compose -f compose.yml -f compose.media.yml up --build -d --wait
docker compose -f compose.yml -f compose.media.yml exec classroom /usr/local/bin/classroom add-teacher teacher
```

| Variable | Local default | Use |
| --- | --- | --- |
| `CLASSROOM_MEDIA_WS_URL` | `ws://127.0.0.1:17880` | Browser signaling origin. Use `wss://media.example.org` with an HTTPS classroom. |
| `CLASSROOM_MEDIA_KEY` | `classroom` | Key name in the JSON file. |
| `CLASSROOM_MEDIA_KEYS_PATH` | `./.env.livekit-keys.json` | Key file on the Docker host. |
| `LIVEKIT_HTTP_PORT` | `17880` | Loopback signal and room API listener. |
| `LIVEKIT_TCP_PORT` | `17881` | WebRTC TCP fallback port. |
| `LIVEKIT_UDP_PORT` | `17882` | Single multiplexed WebRTC UDP port. |
| `LIVEKIT_NODE_IP` | `127.0.0.1` | ICE address reachable by the students. Use an actual host address for network access. |
| `LIVEKIT_USE_EXTERNAL_IP` | `false` | Enable external address discovery when the deployment requires it. |
| `LIVEKIT_LOOPBACK_CANDIDATE` | `true` | Enables same-host ICE for local testing. Set to `false` for network deployment. |

The media overlay uses Linux host networking. In an HTTPS deployment, terminate TLS at a reverse proxy. Point the classroom hostname to the classroom HTTP listener and the media hostname to LiveKit's loopback listener. Forward WebSocket traffic for LiveKit and keep the `/twirp/` administrative routes private. Make the advertised ICE UDP port and TCP fallback reachable directly. Verify connections from outside the LAN, and configure TURN separately if required by restrictive networks. Restart both services together to clear an interrupted lesson. [LiveKit deployment](https://docs.livekit.io/transport/self-hosting/deployment/) · [LiveKit ports](https://docs.livekit.io/transport/self-hosting/ports-firewall/)

## Run the Windows browser test

Install the Rust and SQLite prerequisites from the [local guide](local.md), download the Windows LiveKit 1.14.1 server binary from its release, then run `npm ci --ignore-scripts` in the repository. The test needs Chromium from Playwright or an installed Chromium executable such as Edge.

```powershell
.\bench\test-media-windows.ps1 -LiveKitServer 'C:\path\livekit-server.exe' -BrowserExecutable 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe' -Headless
```

The runner starts both services on loopback with a disposable account. It drives separate teacher and guest contexts, sends synthetic microphone and camera streams, shares a dedicated slide tab and checks audio energy and received video frames. It samples the two server working sets about twice per second and closes the test services. The default ports are 3120 for Classroom and 17880–17882 for LiveKit. [LiveKit v1.14.1 release](https://github.com/livekit/livekit/releases/tag/v1.14.1)
