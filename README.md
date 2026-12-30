# Classroom

An independent, open-source project for running small online classes on one modest server. The working name is Classroom. The Persian-first local web prototype implements room admission, teacher controls, question turns and chat.

[سند اولیهٔ محصول، فیچرها و معماری](docs/overview.fa.md) · [پرامپت جامع توسعه](docs/PROJECT-PROMPT.fa.md) · [راهنمای اجرای محلی](docs/local.fa.md) · [Reference measurements](bench/README.md)

## What works today

- One assigned teacher can start and end a session. A guest supplies a display name and waits for the teacher, or joins a live session.
- The maximum is 20 participants, including the teacher. A guest can request a turn without duplicate queue entries.
- Only the assigned teacher can grant a guest audio publishing permission. The guest chooses whether to enable their mic.
- Ending a session clears its queue and grants. Commands scoped to a previous session or another room are rejected.

## اجرای محلی

Rust 1.101.0 و Cargo را نصب کن. در لینوکس ابزار ساخت C برای SQLite لازم است. برای Windows x64 از Rust با هدف GNU و MinGW-w64 binutils روی PATH استفاده کن و در PowerShell 7.4 یا بالاتر، SQLite را آماده کن.

```powershell
.\bench\setup-sqlite-windows.ps1
```

```sh
cargo test --locked
cargo run --locked -- add-teacher teacher
cargo run --locked -- serve
```

مرورگر را روی [نشانی محلی](http://127.0.0.1:3100/) باز کن. با استاد وارد شو، کلاس بساز و لینک را در یک مرورگر خصوصی باز کن تا مسیر دانشجو را ببینی. حساب و عنوان کلاس در SQLite ذخیره می‌شوند. نشست‌ها، گفت‌وگو و صف صحبت پس از راه‌اندازی دوبارهٔ سرویس از نو شروع می‌شوند. ارتباط صوت و تصویر و آزمون استقرار اینترنتی در مراحل بعدی هستند. [پرامپت توسعه](docs/PROJECT-PROMPT.fa.md)

## Why measure

On a separate Windows loopback experiment, a reference SFU alone used a peak sampled working set of 95.5 MiB for one publisher and 19 viewers. With four publishers and 16 viewers it reached 135.7 MiB. These are measurements of LiveKit, not the memory usage of this Rust library or a full deployment. The raw samples and the protocol are in [bench](bench/README.md).

## License

[Apache-2.0](LICENSE). The repository contains original classroom logic. External reference tools are separate downloads under their own licenses.
