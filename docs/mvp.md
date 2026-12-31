# MVP readiness

[فارسی](mvp.fa.md) · [Product and implementation plan](overview.md)

Classroom is at the **functional preview** stage. Teacher sign-in, reusable invitations, guest waiting, chat, moderation, teacher audio, camera and screen sharing are implemented. Guests may publish their microphone after a teacher grants a turn. Integrated testing received every stream in a local 20-person class for about two minutes on Windows. The Linux amd64 preview includes a prebuilt media bundle. [Media setup](media.md) · [Load test](../bench/README.md)

The MVP is a self-hosted, Persian-first classroom for one teacher and up to 19 guests, on one Linux server. A small school should be able to install it, run a two-hour class from real networks and recover teacher and class data after a failure.

| Order | Remaining work | Acceptance |
| --- | --- | --- |
| 1 | Install on a fresh Linux host. Connect the classroom and media TLS endpoints, configure ICE UDP and TCP, and provide TURN for restricted networks. | A teacher on the LAN and guests on a separate network and mobile internet exchange audio, camera and screen share. Test one restricted network on the TURN path. |
| 2 | Verify reconnect and admission policy. Exercise presenter interruption, guest reload, network changes, lost permissions and revoked microphones. Define whether a removed participant can rejoin an open class. | The session recovers without duplicate seats. An old or revoked identity cannot publish. Ending a lesson stops media for everyone. |
| 3 | Validate the 20-person capacity on Linux. Separate the load generator, run a two-hour class, and exercise ordinary and degraded networks. | Report host and service CPU, RAM, ingress, egress, packet loss, freezes, join and reconnect latency. Evaluate the provisional 256 MiB app-and-SFU target and publish the actual minimum host profile. |
| 4 | Complete routine operator workflows. Document teacher provisioning, password rotation and deactivation. Add actionable web and SFU health status and log guidance. Rehearse backup, restore and upgrade rollback. | An operator follows the guide from a fresh install, restores accounts and class links, and recovers from a failed upgrade in a separate test deployment. |
| 5 | Review access control, public-endpoint rate limits, network exposure, secrets, retention and dependency updates. | Record evidence for the applicable controls and resolve findings that would block an external class pilot. [Security controls](security.md) |
| 6 | Pilot the Persian workflow with teachers and students. Test keyboard access, screen readers, mobile Safari and Chrome, denied media permissions and slow links. | Users complete entry, presentation, questions and exit without assistance. Document device support, including screen capture limitations. |
| 7 | Run a final pilot class and publish the MVP. | Link the tested image bundle and checksum, bilingual installation and recovery guides, capability limits and test results to a tagged release. |

Recording, transcription, payments and multiple servers can be evaluated after the MVP pilot. The interface can add English in a later release.
