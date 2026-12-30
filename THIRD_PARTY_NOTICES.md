# Third-party notices

[فارسی](docs/third-party-notices.fa.md)

The web interface includes the variable WOFF2 font from Vazirmatn v33.003. The font program is distributed under the SIL Open Font License 1.1. Its original notice accompanies the font in this repository and in the Docker image at `/usr/share/licenses/classroom/Vazirmatn-OFL.txt`. [Upstream release](https://github.com/rastikerdar/vazirmatn/releases/tag/v33.003) · [Original license and copyright](web/fonts/OFL.txt)

Rust and browser-test dependencies are recorded in `Cargo.lock` and `package-lock.json`. Container base images are referenced by digest in the [Dockerfile](Dockerfile).

The optional media interface uses the official LiveKit JavaScript SDK **2.26.3**, distributed under Apache-2.0. The vendored UMD build comes from the upstream npm package. Its license is included in the application image. The separately run LiveKit Server is version **1.14.1**. [SDK and source](https://github.com/livekit/client-sdk-js) · [SDK package](https://www.npmjs.com/package/livekit-client/v/2.26.3) · [SDK license](web/vendor/LiveKit-LICENSE.txt) · [LiveKit Server](https://github.com/livekit/livekit/tree/v1.14.1)
