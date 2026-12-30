# Contributing

Read the [product brief](docs/overview.fa.md) and [implementation plan](docs/PROJECT-PROMPT.fa.md). Open a topic branch from main. Include a concrete user scenario and validation in the pull request. Use localized Persian strings in the browser and keep HTTP error codes independent of the displayed language.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. Report the platform and configuration for benchmark claims. Use synthetic media and accounts for tests.
