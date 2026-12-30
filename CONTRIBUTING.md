# Contributing

[فارسی](docs/contributing.fa.md)

Read the [product brief](docs/overview.md) and [development plan](docs/PROJECT-PROMPT.md). Open an issue for a user-facing change and use a topic branch from `main`. Describe the behavior, rationale and validation in the pull request. Update affected English and Persian documentation together. Use natural Persian in browser copy and keep API error codes language-independent.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. For UI changes, also run the browser suite against a disposable installation. Use synthetic accounts and content. For benchmarks, provide the hardware, operating system, workload and measurement method.

```sh
npm ci --ignore-scripts
npx playwright install chromium webkit
CLASSROOM_TEST_URL=http://127.0.0.1:3100 npm run test:e2e
```

Set `CLASSROOM_TEST_PASSWORD` in the shell first. The suite expects a disposable teacher named `teacher-ci`. Override the username with `CLASSROOM_TEST_TEACHER`. Tests create classes and finish sessions. For Linux systems missing browser libraries, use `npx playwright install --with-deps chromium webkit`.

[Code of conduct](CODE_OF_CONDUCT.md) · [Docker and test images](docs/docker.md) · [Private vulnerability reporting](SECURITY.md)

Maintainers can prepare a draft prerelease on a specific tested commit in GitHub, then run **Publish tested preview** on `main` with the tag and successful Checks run ID. The workflow matches the draft commit, verifies the archive checksum and publishes the archive with the prerelease.
