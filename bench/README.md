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

## Load test with one teacher and 19 guests

The Windows benchmark opens 20 independent Chrome contexts against the application and the local LiveKit 1.14.1 SFU. The teacher uses the browser controls to publish a synthetic microphone, a synthetic camera and an animated tab. The 19 guests join in waves of five and publish no RTP tracks. The Windows test profiles grant microphone permission for ICE gathering with the fake device. The test checks the actual tab in every guest browser, then verifies fresh audio and decoded camera and screen frames for all 19 guests over the measured window.

Both runs used Chrome 159 on the same Windows 11 host with six logical CPUs. They warm up for 15 seconds and target 120 seconds of steady playback. Classroom HTTP, LiveKit signaling and metrics bind to loopback. WebRTC uses UDP on an address assigned to that same host.

The runner samples process working sets and CPU times about once per second. Process CPU percentages use one logical core as 100%. Whole-host CPU includes the browsers and the rest of Windows. Bandwidth comes from the SFU packet-byte counters, along with browser RTP stats to check reception by source. The HTTP response and SDK sizes come from browser Resource Timing. [LiveKit counters](https://github.com/livekit/livekit/blob/v1.14.1/pkg/telemetry/prometheus/packets.go) · [WebRTC stats](https://www.w3.org/TR/webrtc-stats/) · [Windows CPU counters](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)

### Reproduce the load test

Use the [Windows test prerequisites](../docs/media.md). Set the LiveKit and Chrome paths and choose an IPv4 address assigned to the test machine. The runner prints the directory containing `summary.json`, `process.csv` and `webrtc.json`.

```powershell
$livekit = 'C:\path\livekit-server.exe'
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$ownIp = '192.168.1.10'
.\bench\test-media-windows.ps1 -LiveKitServer $livekit -BrowserExecutable $chrome -Headless -LoadSeconds 120 -LoadGuests 19 -LoadJoinBatch 5 -MediaNodeIp $ownIp
```

### Measured results

| Metric | Before | With precompressed SDK |
| --- | ---: | ---: |
| Measured steady window | 119.15 s | 119.78 s |
| Guests receiving each of microphone, camera and screen | 19/19 | 19/19 |
| Peak sampled Classroom working set | 11.51 MiB | 11.10 MiB |
| Peak sampled LiveKit working set | 173.88 MiB | 161.23 MiB |
| Classroom CPU, mean / p95 of one logical core | 0.16% / 1.55% | 0.34% / 1.55% |
| LiveKit CPU, mean / p95 of one logical core | 11.51% / 19.75% | 11.66% / 19.88% |
| Whole-host CPU, mean / p95 | 54.37% / 75.37% | 82.73% / 100% |
| LiveKit ingress, mean | 0.26 Mbps | 0.22 Mbps |
| LiveKit egress, mean / p95 of sampled intervals | 4.69 / 18.08 Mbps | 4.10 / 15.19 Mbps |
| Classroom HTTP responses, mean | 0.04 Mbps | 0.04 Mbps |
| Median decoded camera / screen frames per second | 19.70 / 12.00 | 17.61 / 11.99 |
| Camera / screen freeze events across guests | 38 / 0 | 87 / 21 |
| SDK response bytes for 20 fresh browsers | 13,113,920 | 3,348,840 |

Both runs reported zero lost RTP packets on all three received tracks. The 20 browser contexts shared the test host with both services. The second run reached 100% host CPU at p95 while the two measured services averaged 0.12 of one logical core combined. This local workload characterizes a colocated load generator and server. SFU throughput, CPU and working-set variations reflect the individual runs.

The bundle was the largest cold application response. Serving the same JavaScript as a precompressed gzip response reduced the 20 downloads by **74.5%**. Browser negotiation still offers the original asset to clients that prefer identity encoding. [Baseline summary](samples/media-load-20-before.json) · [Optimized summary](samples/media-load-20-after.json)
