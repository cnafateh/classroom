# بستهٔ رسانهٔ Classroom برای لینوکس amd64

[English](INSTALL.md)

بسته شامل ایمیج‌های آمادهٔ Classroom و LiveKit برای لینوکس amd64، فایل‌های Compose و الگوی تنظیمات محیط است. از Docker Compose نسخهٔ ۲٫۲۴٫۴ یا جدیدتر استفاده کن. در ویندوز، Docker Desktop را با WSL 2 و در حالت کانتینر لینوکسی اجرا کن.

## ویندوز با Docker Desktop

دستورها را در PowerShell 7 و از پوشهٔ دانلود اجرا کن. پورت وب و سیگنال‌دهی روی loopback و پورت‌های WebRTC روی رابط مجازی خصوصی WSL در دسترس‌اند.

```powershell
$bundle = 'classroom-media-linux-amd64.tar.gz'
$expected = (Get-Content "$bundle.sha256" -Raw).Split(' ')[0]
if ((Get-FileHash $bundle -Algorithm SHA256).Hash -ne $expected) { throw 'Checksum mismatch' }
tar -xzf $bundle
Set-Location classroom-media-linux-amd64
Copy-Item .env.example .env
$bridgeIp = Get-NetIPAddress -AddressFamily IPv4 |
  Where-Object { $_.InterfaceAlias -like 'vEthernet (WSL*' -and $_.AddressState -eq 'Preferred' } |
  Select-Object -First 1 -ExpandProperty IPAddress
if (!$bridgeIp) { throw 'Start Docker Desktop with its WSL 2 backend and check the WSL adapter' }
Add-Content .env "LIVEKIT_BRIDGE_HOST_IP=$bridgeIp"
$key = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32)).ToLowerInvariant()
@{classroom = $key} | ConvertTo-Json -Compress | Set-Content -Encoding utf8 .env.livekit-keys.json
docker image load -i images.tar.gz
$env:COMPOSE_FILE = 'compose.yml;compose.media.yml;compose.package.yml;compose.bridge.yml'
docker compose up -d --no-build --pull never --wait
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

## لینوکس amd64

دستورها را از پوشهٔ دانلود اجرا کن. پیکربندی پیش‌فرض رسانه در لینوکس از شبکهٔ میزبان استفاده می‌کند.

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
docker compose exec classroom /usr/local/bin/classroom add-admin admin
```

## آزمون و توقف

در خود میزبان Docker نشانی `http://127.0.0.1:3100/` را باز کن. با حساب ادمین وارد شو، از بخش **مدرس‌ها** یک حساب بساز و در بخش **اتاق‌ها**، اتاق را به آن مدرس اختصاص بده. ورود آزاد یا ورود با رمز مشترک اتاق را انتخاب کن. با حساب مدرس وارد اتاق شو و در یک پنجرهٔ خصوصی از لینک دعوت به‌عنوان مهمان استفاده کن. جلسه را با حساب مدرس شروع کن و بعد میکروفون، دوربین و اشتراک صفحه را امتحان کن.

برای ارتقای نصب قبلی ابتدا از داده‌های SQLite پشتیبان بگیر. این نسخه موقع راه‌اندازی طرحوارهٔ پایگاه داده را ارتقا می‌دهد و حساب‌های مدرس و لینک‌های دعوت را حفظ می‌کند. [راهنمای پشتیبان‌گیری و مدیریت](https://github.com/cnafateh/classroom/blob/main/docs/docker.fa.md)

پورت وب در `CLASSROOM_HOST_PORT` است. با تغییر آن، `CLASSROOM_ORIGIN` را هم به‌روز کن. اگر `LIVEKIT_HTTP_PORT` را عوض کردی، `CLASSROOM_MEDIA_WS_URL` را هم تغییر بده. در هر شل جدید دوباره `COMPOSE_FILE` را تنظیم کن. برای توقف سرویس‌ها با حفظ داده‌ها، `docker compose down` را اجرا کن.

پیش‌فرض بسته برای تست محلی است. برای تست از دستگاهی دیگر، HTTPS، WSS و دسترسی به پورت‌های ICE را طبق راهنمای نصب تنظیم کن. [راهنمای استقرار رسانه](https://github.com/cnafateh/classroom/blob/main/docs/media.fa.md)
