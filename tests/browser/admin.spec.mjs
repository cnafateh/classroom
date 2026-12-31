import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

test('administrator provisions a teacher and protects a room', async ({ page, browser }, info) => {
  test.skip(info.project.name !== 'desktop');
  const adminPassword = process.env.CLASSROOM_TEST_ADMIN_PASSWORD;
  expect(Boolean(adminPassword), 'Set the disposable administrator password').toBe(true);
  const username = 'teacher-' + randomUUID().slice(0, 8);
  const roomName = 'اتاق مدیریت ' + username;
  const roomPassword = randomUUID();
  const login = async (tab, name, password) => {
    await tab.getByLabel('نام کاربری', { exact: true }).fill(name);
    await tab.getByLabel('رمز عبور', { exact: true }).fill(password);
    await tab.getByRole('button', { name: 'ورود', exact: true }).click();
  };

  await page.goto('/');
  await login(page, 'admin-ci', adminPassword);
  await page.getByRole('button', { name: 'مدرس‌ها', exact: true }).click();
  await page.getByRole('button', { name: 'افزودن مدرس' }).click();
  await page.getByLabel('نام کاربری مدرس').fill(username);
  await page.getByLabel('رمز مدرس', { exact: true }).fill(roomPassword);
  await page.getByRole('button', { name: 'ساخت حساب' }).click();
  await expect(page.locator('#managed-teachers')).toContainText(username);

  await page.getByRole('button', { name: 'اتاق‌ها', exact: true }).click();
  await page.getByRole('button', { name: 'ساخت اتاق' }).click();
  await page.getByLabel('عنوان اتاق').fill(roomName);
  await page.getByLabel('مدرس اتاق').selectOption({ label: username });
  await page.getByLabel('ورود دانشجو').selectOption('protected');
  await page.getByLabel('رمز اتاق', { exact: true }).fill(roomPassword);
  await page.getByRole('button', { name: 'ذخیره اتاق' }).click();
  const link = page.getByRole('link', { name: 'لینک ورود به ' + roomName });
  const invite = new URL(await link.getAttribute('href'), page.url()).href;

  const teacher = await browser.newPage();
  const student = await browser.newPage();
  try {
    await student.goto(invite);
    await student.getByLabel('نام نمایشی').fill('دانشجو');
    const secret = student.getByLabel('رمز اتاق', { exact: true });
    await expect(secret).toHaveJSProperty('required', true);
    await secret.fill('نادرست');
    await student.getByRole('button', { name: 'ورود به کلاس' }).click();
    await expect(student.locator('#feedback')).toContainText('رمز اتاق');
    await secret.fill(roomPassword);
    await student.getByRole('button', { name: 'ورود به کلاس' }).click();
    await expect(student.locator('#status')).toHaveText('در انتظار مدرس');

    await teacher.goto(new URL('/', invite).href);
    await login(teacher, username, roomPassword);
    await teacher.getByRole('link', { name: roomName }).click();
    await teacher.getByRole('button', { name: 'شروع جلسه' }).click();
    await expect(student.locator('#status')).toHaveText('در حال برگزاری');
    await teacher.getByRole('button', { name: 'پایان برای همه' }).click();
    await teacher.getByRole('dialog').getByRole('button', { name: 'پایان جلسه برای همه' }).click();
    await expect(student.getByText('جلسه پایان یافت.')).toBeVisible();
  } finally {
    await teacher.close();
    await student.close();
  }
  await page.getByRole('button', { name: 'تنظیمات اتاق ' + roomName }).click();
  await page.getByLabel('ورود دانشجو').selectOption('open');
  await page.getByRole('button', { name: 'ذخیره اتاق' }).click();
  await expect(page.locator('#managed-rooms')).toContainText('ورود آزاد');
});
