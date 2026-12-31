# کلاس آنلاین

[English](README.md) · [وضعیت ساخت و آزمون](https://github.com/cnafateh/classroom/actions/workflows/checks.yml)

Classroom نمونهٔ آزمایشی متن‌باز و فارسی‌محوری برای برگزاری کلاس‌های کوچک روی یک سرور است. سرویس با Rust نوشته شده و حساب مدرس و لینک کلاس را در SQLite نگه می‌دارد. دانشجو با نام نمایشی از مرورگر وارد می‌شود.

[وضعیت و مسیر MVP](docs/mvp.fa.md) · [ایمیج Classroom در رجیستری](https://github.com/users/cnafateh/packages/container/package/classroom) · [دانلود بستهٔ آفلاین رسانه](https://github.com/cnafateh/classroom/releases)

[فلو و نقش‌های سیستم](docs/system.fa.md) · [معماری و مدل داده](docs/architecture.fa.md) · [مرجع HTTP API](docs/api.fa.md)

## اجرا با Docker

الگوی تنظیمات را به `.env` کپی کن. در لینوکس `cp .env.example .env` و در PowerShell دستور `Copy-Item .env.example .env` را بزن. اگر پورت ۳۱۰۰ اشغال است، یک پورت آزاد و مبدأ مطابق آن انتخاب کن. سپس از ریشهٔ مخزن اجرا کن.

```sh
docker compose up --build -d --wait
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

[صفحهٔ محلی](http://127.0.0.1:3100/) را باز کن، با حساب مدرس وارد شو و کلاس بساز. لینک دعوت را در پنجرهٔ خصوصی باز کن و به‌عنوان مهمان وارد شو. مهمان در همان صفحه منتظر می‌ماند تا مدرس جلسه را شروع کند.

[تنظیمات Docker، دانلود ایمیج و نگهداری](docs/docker.fa.md) · [اجرای بدون Docker](docs/local.fa.md) · [فعال‌کردن صدا، تصویر و اشتراک صفحه](docs/media.fa.md)

## امکانات فعلی

- یک لینک ثابت و یک مدرس احراز هویت‌شده برای هر کلاس.
- ورود مهمان با نام نمایشی و سقف ۲۰ نفر با احتساب مدرس.
- گفت‌وگوی جلسه، صف نوبت و کنترل پایان نوبت، خروج مهمان و پایان جلسه.
- رابط فارسی واکنش‌گرا با فونت وزیرمتن که همراه برنامه ارائه می‌شود.

با راه‌اندازی اختیاری LiveKit، مدرس می‌تواند میکروفون، دوربین و صفحه را به‌اشتراک بگذارد و مهمان بعد از گرفتن نوبت می‌تواند از میکروفون استفاده کند. حساب و لینک کلاس پس از راه‌اندازی مجدد باقی می‌مانند. ورودهای فعال، شرکت‌کنندگان و گفت‌وگو در حافظه‌اند و با راه‌اندازی مجدد پاک می‌شوند.

## توسعه و مشارکت

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[مشارکت](docs/contributing.fa.md) · [سند محصول](docs/overview.fa.md) · [پرامپت توسعه](docs/PROJECT-PROMPT.fa.md) · [کنترل‌های امنیتی](docs/security.fa.md) · [سنجش مرجع](bench/README.fa.md)

کد Classroom با [مجوز Apache-2.0](LICENSE) منتشر شده است. فونت همراه برنامه [مجوز جداگانه](docs/third-party-notices.fa.md) دارد. برای گزارش آسیب‌پذیری از [راهنمای گزارش خصوصی](docs/reporting.fa.md) استفاده کن.
