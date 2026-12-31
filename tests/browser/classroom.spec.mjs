import { expect, test } from '@playwright/test';

async function checkLayout(page) {
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect.poll(() => page.evaluate(async () => {
    await document.fonts.ready;
    return Array.from(document.fonts).some(font =>
      font.family === 'Vazirmatn' && font.status === 'loaded');
  })).toBe(true);
  expect(await page.evaluate(() =>
    document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
}

test('teacher and guest complete a classroom session', async ({ page, browser }, testInfo) => {
  const password = process.env.CLASSROOM_TEST_PASSWORD;
  expect(Boolean(password), 'Set the disposable teacher password').toBe(true);
  const teacher = process.env.CLASSROOM_TEST_TEACHER || 'teacher-ci';
  const title = 'ز'.repeat(89) + ' ' + testInfo.project.name.slice(0, 10);
  const displayName = 'ش'.repeat(64);
  const message = '<img src=x onerror=alert(1)> ' + 'ک'.repeat(320);

  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'ورود به سامانه' })).toBeVisible();
  await checkLayout(page);
  await page.getByLabel('نام کاربری').fill(teacher);
  await page.getByLabel('رمز عبور').fill(password);
  await page.getByRole('button', { name: 'نمایش', exact: true }).click();
  await expect(page.getByLabel('رمز عبور')).toHaveAttribute('type', 'text');
  await page.getByRole('button', { name: 'پنهان‌کردن' }).click();
  await page.getByRole('button', { name: 'ورود', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'کلاس‌های من' })).toBeVisible();
  await checkLayout(page);
  await page.getByLabel('عنوان کلاس').fill(title);
  await page.getByRole('button', { name: 'ساخت کلاس' }).click();
  await expect(page.getByRole('heading', { name: title })).toBeVisible();
  await checkLayout(page);
  const invite = page.url();
  await expect(page.getByLabel('لینک دعوت', { exact: true })).toHaveValue(invite);

  const guestContext = await browser.newContext({
    viewport: testInfo.project.use.viewport,
    isMobile: testInfo.project.use.isMobile,
    hasTouch: testInfo.project.use.hasTouch,
    deviceScaleFactor: testInfo.project.use.deviceScaleFactor,
  });
  try {
    const guest = await guestContext.newPage();
    await guest.goto(invite);
    await expect(guest.getByLabel('نام نمایشی')).toBeVisible();
    await expect(guest.getByRole('link', { name: 'ورود مدرس' }))
      .toHaveAttribute('href', '/?next=' + encodeURIComponent(new URL(invite).pathname));
    await checkLayout(guest);
    await guest.getByLabel('نام نمایشی').fill(displayName);
    await guest.getByRole('button', { name: 'ورود به کلاس' }).click();
    await expect(guest.locator('#status')).toHaveText('در انتظار مدرس');
    await expect(guest.getByRole('button', { name: 'شروع جلسه' })).toHaveCount(0);

    await page.getByRole('button', { name: 'شروع جلسه' }).click();
    await expect(guest.locator('#status')).toHaveText('در حال برگزاری');
    if (testInfo.project.name === 'desktop') {
      await expect.poll(async () => {
        const bounds = await page.getByRole('button', { name: 'پایان برای همه' }).boundingBox();
        return bounds && bounds.y + bounds.height <= page.viewportSize().height;
      }).toBe(true);
    }
    await guest.getByRole('button', { name: 'درخواست نوبت', exact: true }).click();
    const lower = guest.getByRole('button', { name: 'پس‌گرفتن درخواست' });
    await expect(lower).toHaveAttribute('aria-pressed', 'true');
    await guest.reload();
    await expect(lower).toHaveAttribute('aria-pressed', 'true');
    await lower.click();
    await expect(lower).toHaveCount(0);
    await guest.getByRole('button', { name: 'درخواست نوبت', exact: true }).click();
    if (testInfo.project.use.isMobile) await page.getByRole('button', { name: 'حاضرین', exact: true }).click();
    await page.getByRole('button', { name: 'دادن نوبت' }).click();
    await expect(guest.getByText('نوبت صحبت شماست.')).toBeVisible();
    if (testInfo.project.use.isMobile) {
      await guest.getByRole('button', { name: 'گفت‌وگو', exact: true }).click();
      await page.getByRole('button', { name: 'گفت‌وگو', exact: true }).click();
    }
    await guest.getByLabel('پیام', { exact: true }).fill(message);
    await guest.getByRole('button', { name: 'ارسال' }).click();
    await expect(page.locator('#chat')).toContainText(message);
    await expect(page.locator('#chat img')).toHaveCount(0);
    await checkLayout(page);
    await checkLayout(guest);
    if (testInfo.project.use.isMobile) {
      expect((await guest.getByRole('button', { name: 'ارسال' }).boundingBox()).height)
        .toBeGreaterThanOrEqual(44);
    }
    if (testInfo.project.use.isMobile) await page.getByRole('button', { name: 'حاضرین', exact: true }).click();
    await page.getByRole('button', { name: 'پایان نوبت' }).click();
    await expect(guest.getByText('نوبت صحبت شماست.')).toHaveCount(0);
    await page.getByRole('button', { name: 'پایان برای همه' }).click();
    const confirm = page.getByRole('dialog', { name: 'پایان جلسه' });
    await expect(confirm.getByRole('button', { name: 'انصراف' })).toBeFocused();
    await confirm.getByRole('button', { name: 'انصراف' }).click();
    await expect(page.locator('#status')).toHaveText('در حال برگزاری');
    await expect(page.getByRole('button', { name: 'پایان برای همه' })).toBeFocused();
    await page.getByRole('button', { name: 'پایان برای همه' }).click();
    await confirm.getByRole('button', { name: 'پایان جلسه برای همه' }).click();
    await expect(guest.getByText('جلسه پایان یافت.')).toBeVisible();
    await expect(guest.getByLabel('نام نمایشی')).toBeVisible();
  } finally {
    await guestContext.close();
  }

  await page.goto('/');
  const savedClass = page.locator('#classes a[href="' + new URL(invite).pathname + '"]');
  await expect(savedClass).toHaveAccessibleName(title);
  await page.getByRole('button', { name: 'خروج', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'ورود به سامانه' })).toBeVisible();
});
