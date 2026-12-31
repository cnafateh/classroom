# اجرای Classroom با Docker

[English](docker.md)

Compose پایه کلاس و گفت‌وگو را اجرا می‌کند. برای صدا، تصویر و اشتراک صفحه از [پیکربندی LiveKit](media.fa.md) استفاده کن.

## اولین اجرا

Docker با Compose v2 لازم است. در ویندوز Docker Desktop را در حالت کانتینر لینوکس اجرا کن. در ریشهٔ پروژه `.env.example` را به `.env` کپی کن و مطمئن شو پورت میزبان آزاد است.

```sh
docker compose config --quiet
docker compose up --build -d --wait
docker compose ps
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

وقتی پرسید، یک رمز ۱۲ تا ۱۲۸ نویسه‌ای وارد کن. نام کاربری مدرس باید ۳ تا ۴۰ حرف کوچک انگلیسی، رقم یا خط تیره داشته باشد. برای افزودن مدرس دیگر، همین دستور را با نام دیگری اجرا کن. در راه‌اندازی خودکار، یک خط از ابزار مدیریت اسرار به `docker compose exec -T classroom /usr/local/bin/classroom add-teacher teacher --password-stdin` بده. رمز در ابزار اسرار نگه‌داری می‌شود و پایگاه داده هش آن را ذخیره می‌کند.

## راه‌اندازی پنل مدیریت

اولین حساب ادمین را روی میزبان Docker بساز و از صفحهٔ معمول ورود، وارد پنل شو.

```sh
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

از بخش **مدرس‌ها** حساب بساز و از **اتاق‌ها** مدرس مسئول، لینک دعوت و سیاست ورود آزاد یا با رمز را تنظیم کن. قبل از ارتقای نصب قبلی از طرحوارهٔ ۱، از داده‌های SQLite نسخهٔ پشتیبان بگیر.

## دریافت ایمیج از رجیستری

[ایمیج Classroom در GitHub Packages](https://github.com/users/cnafateh/packages/container/package/classroom) برای لینوکس amd64 ساخته شده است. در فایل `.env` مقدار `CLASSROOM_IMAGE=ghcr.io/cnafateh/classroom:0.4.0` را بگذار و این دستورها را از ریشهٔ مخزن اجرا کن.

```sh
docker compose pull classroom
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

[گردش کار انتشار ایمیج](https://github.com/cnafateh/classroom/actions/workflows/publish-container.yml) خروجی اجرای موفق Checks مربوط به کامیت نسخه در شاخهٔ `main` را منتشر می‌کند. برای انتشار ایمیج یک نسخهٔ موجود، تگ آن را در گزینهٔ **Run workflow** وارد کن.

## بارگذاری ایمیج از آرشیو

آرشیو و فایل هش را از [انتشارهای GitHub](https://github.com/cnafateh/classroom/releases) بگیر یا خروجی `classroom-linux-amd64` را از یکی از [اجراهای موفق Checks روی main](https://github.com/cnafateh/classroom/actions/workflows/checks.yml?query=branch%3Amain) دانلود کن. ایمیج‌ها برای لینوکس amd64 هستند. برای معماری دیگر از Dockerfile بساز. هش را بررسی و ایمیج را بارگذاری کن.

```sh
sha256sum -c classroom-linux-amd64.tar.gz.sha256
docker load -i classroom-linux-amd64.tar.gz
```

در PowerShell خروجی `(Get-FileHash .\classroom-linux-amd64.tar.gz -Algorithm SHA256).Hash` را با فایل هش مقایسه کن. مقدار `CLASSROOM_IMAGE` در `.env` را از خروجی `docker load` بردار. برای نمونه، تگ نسخهٔ منتشرشده `classroom:0.4.0` و تگ خروجی Checks برابر `classroom:local` است. از ریشهٔ مخزن `docker compose up -d --no-build --pull never --wait` را اجرا کن.

## متغیرهای محیطی

| متغیر | نمونه | کاربرد |
| --- | --- | --- |
| `CLASSROOM_IMAGE` | `classroom:local` | تگ ایمیج برای ساخت یا اجرا. |
| `CLASSROOM_HOST_IP` | `127.0.0.1` | نشانی میزبان برای پورت منتشرشده. |
| `CLASSROOM_HOST_PORT` | `3100` | پورت HTTP روی میزبان Docker. |
| `CLASSROOM_INTERNAL_PORT` | `3100` | پورت HTTP داخل کانتینر. Compose از روی آن `CLASSROOM_BIND` را تعیین می‌کند. |
| `CLASSROOM_ORIGIN` | `http://127.0.0.1:3100` | مبدأ دقیق مرورگر، بدون مسیر یا اسلش آخر. برنامه تطابق Host را بررسی می‌کند. |
| `CLASSROOM_ALLOW_LOCAL_HTTP` | `true` | فعال کردن HTTP با مبدأ loopback از داخل کانتینر. برای HTTPS مقدار را `false` بگذار. |
| `CLASSROOM_DB` | `/data/classroom.db` | مسیر قابل‌نوشتن SQLite در volume. آن را زیر `/data` نگه دار. |
| `CLASSROOM_LOG_MAX_SIZE` | `5m` | اندازهٔ هر فایل لاگ پیش از چرخش در Docker. |
| `CLASSROOM_LOG_MAX_FILES` | `3` | تعداد فایل‌های لاگ نگه‌داری‌شده. |

## پراکسی معکوس و نگهداری

اگر پراکسی TLS روی همان میزبان است، پورت Docker را روی loopback نگه دار. `CLASSROOM_ORIGIN=https://class.example.org` و `CLASSROOM_ALLOW_LOCAL_HTTP=false` را تنظیم کن. مقصد پراکسی `http://127.0.0.1:3100` باشد و پراکسی `Host` و `Origin` اصلی مرورگر را حفظ کند. HTTPS در پراکسی خاتمه پیدا می‌کند. برای اعمال تنظیمات، `docker compose up -d --wait` را اجرا کن و با نشانی عمومی وارد شو. پیش از انتشار اینترنتی، [وضعیت بررسی امنیت](security.fa.md) را مرور کن.

برای عیب‌یابی از `docker compose logs --tail=100 classroom` و `docker compose ps` استفاده کن. `docker compose stop classroom` برنامه را متوقف می‌کند. `docker compose down` کانتینرها را حذف می‌کند و volume باقی می‌ماند. volume حساب مدرس و لینک کلاس را نگه می‌دارد. برای پشتیبان‌گیری آفلاین سرویس را متوقف کن و تمام volume، از جمله فایل‌های جانبی SQLite را ذخیره کن. پیش از ارتقا، بازیابی را در یک نصب جداگانه آزمایش کن.
