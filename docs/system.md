# Classroom behavior

[فارسی](system.fa.md) · [Architecture and data](architecture.md) · [HTTP API](api.md)

This reference describes the implementation in the 0.2 series. See [MVP readiness](mvp.md) for planned work and acceptance criteria.

## Core concepts

| Concept | Meaning |
|---|---|
| Class | A durable record with a title, a single teacher owner and a reusable invitation at `/class/{slug}`. |
| Lesson | One live occurrence of a class. Each start after an end creates a fresh generation. A class can have one active lesson. |
| Guest | A temporary, class-scoped identity created when a visitor submits a display name. Guests with identical names have separate identities. |
| Media room | A LiveKit room for one lesson generation. The app authorizes members before issuing a media ticket. |

## Roles and permissions

| Capability | Visitor with link | Guest in class | Owning teacher | Server operator |
|---|---|---|---|---|
| Read title and session status | Yes | Yes | Yes | Uses a teacher or guest identity in the browser |
| Join the class with a display name | Becomes a guest | Can reuse the same valid guest identity | Uses teacher access | Through the browser as a guest |
| List and create owned classes | — | — | Yes | Provision a teacher through CLI |
| Start or end the lesson | — | — | Yes | Through the owning teacher account |
| Read roster and speaking queue from Classroom | — | — | Yes | Through the owning teacher account |
| Chat and receive media | — | During a live lesson | During a live lesson | Through the corresponding browser role |
| Request or withdraw a turn, leave the class | — | Own requests and membership | — | — |
| Grant or revoke a turn, remove a guest | — | — | Yes | Through the owning teacher account |
| Publish microphone audio | — | After a grant and a click by the guest | Yes, on demand | Through the corresponding browser role |
| Publish camera and screen | — | — | Yes, on demand | Through the owning teacher account |
| Configure services, keys, and database | — | — | — | Host access |

Ownership is evaluated per class. A teacher opening another teacher's link can enter as a guest. Operator access comes from the host or container management boundary. Account provisioning uses `classroom add-teacher`. The browser's teacher dashboard lists that teacher's classes.

## User flows

1. **Provision and invite.** The operator adds a teacher. The teacher signs in, creates a class with a title, opens it and shares its reusable URL.
2. **Enter and start.** The visitor opens the URL and enters a display name. The application reserves a guest seat. Before the first start the guest sees a waiting state. With an active lesson the guest enters directly. Guests already on the page see the lesson after their next state refresh. The default refresh delay is 2.5 seconds, or 7 seconds after an error.
3. **Present and participate.** During a live lesson, the teacher and guests can chat. With media configured, their browsers connect to LiveKit. A teacher enables the microphone or camera explicitly and selects a tab, window or display for screen sharing. A guest can use audio-only mode to unsubscribe from video. The browser can ask for device permission or require a click to start audio playback.
4. **Manage the floor.** A guest raises a hand or withdraws it. The teacher sees the queue in request order and can select a queued guest when the floor is free. The grant enables a microphone button for that guest. The guest must click it so the app can apply microphone-only permission at the SFU and the browser can capture audio. Ending the turn revokes publishing permission.
5. **Leave or recover.** A guest can leave independently. The teacher can remove a guest from the current lesson. Open invitations allow a removed guest to submit a new name and join again when capacity is available. With a valid membership and live generation, a reloaded page can obtain a fresh media ticket. The SDK handles reconnect attempts and the UI offers a retry after a failed connection.
6. **End.** The teacher confirms **End for everyone**. The application closes the media room when applicable, invalidates the class's guest memberships, and clears the queue, speaker and chat. The invitation stays usable. Guests entering between lessons wait for the next start, while the class status continues to show `ended` until the next start.

With media configured, the preparation and guest entry screens offer an optional camera and microphone check. Device capture starts on request, stays in the browser, and stops when the preview closes. In the live view, a shared screen takes the main stage and the teacher camera moves to an inset. The responsive layout places chat and moderation below the stage on narrow screens. Keyboard navigation follows the visible controls, and confirmation dialogs return focus to their trigger. [WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [Google Meet device check](https://support.google.com/meet/answer/10409699)

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Live: Owner starts
    Live --> Ended: Owner ends
    Ended --> Live: Owner starts a new lesson
```

## Implemented feature scope

- Capacity is **one teacher seat and up to 19 guest seats**, including guests waiting before start. There are up to 100 saved classes per teacher. Title, display name and chat text limits are 100, 64 and 500 Unicode characters after trimming.
- Chat keeps the latest **40** text messages per live lesson. The teacher is labeled «مدرس» in chat. The application renders names and messages as text.
- The web interface is Persian RTL and uses a locally bundled Vazirmatn font. The base installation provides admission, chat and speaking-turn controls. LiveKit adds WebRTC audio, camera and screen sharing.
- Media supports teacher camera and screen at the same time, camera and screen previews, and one guest microphone grant at a time. Screen sharing depends on browser capture support and carries screen video. Teacher voice comes from the microphone.

[Deployment and browser test](media.md) · [Load-test evidence](../bench/README.md)
