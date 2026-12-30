# مشارکت در پروژه

[English](../CONTRIBUTING.md)

[سند محصول](overview.fa.md) و [برنامهٔ توسعه](PROJECT-PROMPT.fa.md) را بخوان. برای تغییر رو‌به‌کاربر issue باز کن و شاخهٔ موضوعی را از `main` بساز. در درخواست ادغام، رفتار، دلیل و نحوهٔ آزمون تغییر را توضیح بده. مستند فارسی و انگلیسی مرتبط را هم‌زمان به‌روز کن. در رابط از فارسی طبیعی استفاده کن و کدهای خطای API را از زبان نمایش مستقل نگه دار.

`cargo fmt --check`، `cargo clippy --locked --all-targets -- -D warnings` و `cargo test --locked` را اجرا کن. برای تغییر رابط، آزمون مرورگر را هم روی نصب آزمایشی اجرا کن. از حساب و محتوای ساختگی استفاده کن. در گزارش بنچمارک، سخت‌افزار، سیستم‌عامل، سناریو و روش اندازه‌گیری را ثبت کن.

```sh
npm ci --ignore-scripts
npx playwright install chromium webkit
CLASSROOM_TEST_URL=http://127.0.0.1:3100 npm run test:e2e
```

قبل از اجرا `CLASSROOM_TEST_PASSWORD` را در محیط شل تنظیم کن. نام مدرس آزمایشی `teacher-ci` است و می‌توانی با `CLASSROOM_TEST_TEACHER` تغییرش بدهی. آزمون‌ها کلاس می‌سازند و جلسه را پایان می‌دهند. اگر کتابخانه‌های مرورگر روی لینوکس موجود نیست، از `npx playwright install --with-deps chromium webkit` استفاده کن.

[آیین رفتار](code-of-conduct.fa.md) · [Docker و ایمیج آزموده‌شده](docker.fa.md) · [گزارش خصوصی آسیب‌پذیری](reporting.fa.md)
