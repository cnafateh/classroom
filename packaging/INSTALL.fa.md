# بستهٔ رسانهٔ Classroom برای لینوکس amd64

[English](INSTALL.md)

هر دو ایمیج لینوکس amd64 داخل بسته‌اند. برای اجرا به Docker Engine و Compose v2 با پشتیبانی از !reset نیاز داری. Classroom و LiveKit از شبکهٔ میزبان لینوکس استفاده می‌کنند.

در پوشهٔ دانلود ابتدا هش را بررسی و فایل را باز کن.

```sh
sha256sum -c classroom-media-linux-amd64.tar.gz.sha256
tar -xzf classroom-media-linux-amd64.tar.gz
cd classroom-media-linux-amd64
```

برای نصب تازه، فایل تنظیمات را کپی کن و یک کلید بساز تا هر دو کانتینر غیرریشه بتوانند آن را بخوانند. برای راه‌اندازی‌های بعدی همان فایل کلید را نگه دار.

```sh
cp .env.example .env
umask 077
printf '{"classroom":"%s"}\n' "$(openssl rand -hex 32)" > .env.livekit-keys.json
sudo chown 65532:65532 .env.livekit-keys.json
docker image load -i images.tar.gz
export COMPOSE_FILE=compose.yml:compose.media.yml:compose.package.yml
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-teacher teacher
```

در خود میزبان Docker نشانی http://127.0.0.1:3100/ را باز کن. با حساب مدرس کلاس بساز، لینک را در پنجرهٔ خصوصی باز کن، نام مهمان را وارد کن و پس از شروع جلسه میکروفون، دوربین و اشتراک صفحه را امتحان کن. پورت‌ها و مبدأ مرورگر در .env تنظیم می‌شوند. در هر شل جدید، پیش از اجرای دستورهای docker compose همین بسته دوباره COMPOSE_FILE را تنظیم کن.

پیش‌فرض بسته برای تست محلی است. برای تست از دستگاهی دیگر، HTTPS، WSS و دسترسی به پورت‌های ICE را طبق راهنمای نصب تنظیم کن. [راهنمای استقرار رسانه](https://github.com/cnafateh/classroom/blob/main/docs/media.fa.md)
