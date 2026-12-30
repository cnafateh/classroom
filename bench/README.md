# Reference resource measurements

[فارسی](README.fa.md)

## Classroom service

The Rust 1.101.0 release binary ran on Windows 11. HTTP requests over loopback admitted 19 guest sessions and one teacher to a room. One additional guest received HTTP 409. The test observed 19 guests and repeatedly queried their state. The process working set was **8.95 MiB** before the scenario and **9.51 MiB** afterward. Those two samples give no peak measurement. They exclude browsers, media, TLS and host overhead.

## Standalone media reference

LiveKit 1.14.1 and LiveKit CLI 3.0.2 ran on one Windows 11 host with six logical processors. Signaling and UDP used loopback and the media was synthetic. The scope excludes TLS, TURN, databases and browsers. Samples were collected about once per second during part of each run.

| Scenario | Connections | Duration | Samples | Peak sampled working set | Peak private memory |
|---|---:|---:|---:|---:|---:|
| Idle | 0 | Before load | 1 | 37.4 MiB | 65.3 MiB |
| Lecture | 1 publisher + 19 viewers | 40 s | 15 | 95.5 MiB | 119.1 MiB |
| Interactive | 4 publishers + 16 viewers | 45 s | 25 | 135.7 MiB | 158.1 MiB |

The CLI reported 38 of 38 successful subscriptions in lecture mode and 128 of 128 in interactive mode, with aggregate receive rates of 38.7 and 44.0 Mbps. The loopback runs reported zero packet loss. [Lecture samples](samples/lecture.csv) · [Interactive samples](samples/interactive.csv)

## Reproduce

Download the release binaries, validate SHA-256 against their release metadata and place them at the following relative paths under a tools directory.

- `livekit/livekit-server.exe` from [LiveKit v1.14.1](https://github.com/livekit/livekit/releases/tag/v1.14.1).
- `livekit-cli/lk.exe` from [LiveKit CLI v3.0.2](https://github.com/livekit/livekit-cli/releases/tag/v3.0.2).

From the repository root in PowerShell 7.4 or later, with local ports 17880 and 17882 free, run the following.

```powershell
.\bench\run.ps1 -ToolsDirectory 'C:\path\to\binaries' -Scenario lecture -Seconds 40
.\bench\run.ps1 -ToolsDirectory 'C:\path\to\binaries' -Scenario interactive -Seconds 45
```

The script closes its test processes and prints the report and CSV paths. A 20-second verification run recorded a 94.9 MiB peak sample and 38 successful subscriptions. Full-product Linux measurements, external networking and a two-hour session are planned. [LiveKit benchmarking guide](https://docs.livekit.io/transport/self-hosting/benchmark/)

## Integrated classroom media test

On Windows 11 with the Rust release binary, LiveKit 1.14.1 and Edge 159, two isolated browser contexts completed a real loopback WebRTC lesson. The test checked received audio energy, camera frames, the color of a dedicated shared tab, stopping video in audio-only mode, guest microphone permission and revocation, reconnect and session close.

| Process | Idle working set | Peak sampled working set |
|---|---:|---:|
| Classroom | 8.31 MiB | 9.92 MiB |
| LiveKit | 38.52 MiB | 90.25 MiB |

The successful test took 19.2 seconds with 38 working-set samples at roughly 500 ms intervals. The browser used a synthetic camera and microphone and captured an actual test tab. Browser processes, the OS, TLS and TURN are outside these two process measurements. The table documents the integrated two-participant scenario. [Test setup and reproduction](../docs/media.md)
