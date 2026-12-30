# Classroom

An independent, open-source project for running small online classes on one modest server. The working name is Classroom. The current deliverable is a Rust library for classroom policy and a repeatable reference experiment for media costs.

[سند اولیهٔ محصول، فیچرها و معماری](docs/overview.fa.md) · [پرامپت جامع توسعه](docs/PROJECT-PROMPT.fa.md) · [Reference measurements](bench/README.md)

## What works today

- One assigned teacher can start and end a session. A guest supplies a display name and waits for the teacher, or joins a live session.
- The maximum is 20 participants, including the teacher. A guest can request a turn without duplicate queue entries.
- Only the assigned teacher can grant a guest audio publishing permission. The guest chooses whether to enable their mic.
- Ending a session clears its queue and grants. Commands scoped to a previous session or another room are rejected.

## Run the policy example

Use the stable Rust toolchain with edition 2024 support. The core has no third-party dependencies.

```sh
cargo test --locked --offline
cargo run --locked --offline --example lesson
```

The example runs entirely in memory. Its IDs stand in for trusted server identities. Authentication, persistence, the browser client and media transport are planned integration work. The library is not a deployable conferencing server yet.

## Why measure

On a separate Windows loopback experiment, a reference SFU alone used a peak sampled working set of 95.5 MiB for one publisher and 19 viewers. With four publishers and 16 viewers it reached 135.7 MiB. These are measurements of LiveKit, not the memory usage of this Rust library or a full deployment. The raw samples and the protocol are in [bench](bench/README.md).

## License

[Apache-2.0](LICENSE). The repository contains original classroom logic. External reference tools are separate downloads under their own licenses.
