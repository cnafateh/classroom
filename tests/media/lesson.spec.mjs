import { expect, test } from '@playwright/test';

function recordPeerConnections() {
  const NativePeerConnection = window.RTCPeerConnection;
  window.testPeerConnections = [];
  window.RTCPeerConnection = class extends NativePeerConnection {
    constructor(...args) {
      super(...args);
      window.testPeerConnections.push(this);
    }
  };
}

function inboundAudioEnergy(page) {
  return page.evaluate(async () => {
    let energy = 0;
    for (const connection of window.testPeerConnections) {
      if (connection.connectionState === 'closed') continue;
      const stats = await connection.getStats();
      stats.forEach(report => {
        if (report.type === 'inbound-rtp' && report.kind === 'audio') {
          energy += report.totalAudioEnergy || 0;
        }
      });
    }
    return energy;
  });
}

function videoFrames(figure) {
  return figure.locator('video').evaluate(video =>
    video.videoWidth > 0 ? video.getVideoPlaybackQuality().totalVideoFrames : 0);
}

async function presentedColor(figure) {
  return figure.locator('video').evaluate(video => {
    if (!video.videoWidth) return { matches: false };
    const canvas = document.createElement('canvas');
    canvas.width = 1;
    canvas.height = 1;
    const ctx = canvas.getContext('2d');
    ctx.drawImage(video, Math.floor(video.videoWidth / 2), Math.floor(video.videoHeight / 2), 1, 1, 0, 0, 1, 1);
    const [red, green, blue] = ctx.getImageData(0, 0, 1, 1).data;
    return { red, green, blue, matches: red > 165 && green < 120 && blue < 120 };
  });
}

test('teacher and guest exchange WebRTC audio, camera, and a shared tab', async ({ browser, baseURL }) => {
  const password = process.env.CLASSROOM_TEST_PASSWORD;
  expect(Boolean(password), 'Set a disposable teacher password').toBe(true);
  const username = process.env.CLASSROOM_TEST_TEACHER || 'teacher-ci';
  const teacher = await browser.newContext({ baseURL, permissions: ['microphone', 'camera'] });
  const guest = await browser.newContext({ baseURL, permissions: ['microphone'] });
  try {
    await teacher.addInitScript(recordPeerConnections);
    await guest.addInitScript(recordPeerConnections);
    const instructor = await teacher.newPage();
    await instructor.goto('/');
    await instructor.getByLabel('نام کاربری').fill(username);
    await instructor.getByLabel('رمز عبور').fill(password);
    await instructor.getByRole('button', { name: 'ورود', exact: true }).click();
    await instructor.getByLabel('عنوان کلاس').fill('آزمون رسانه');
    await instructor.getByRole('button', { name: 'ساخت کلاس' }).click();
    await expect(instructor.getByRole('heading', { name: 'آزمون رسانه' })).toBeVisible();
    await instructor.getByRole('button', { name: 'بررسی دوربین و میکروفون' }).click();
    const devices = instructor.getByRole('dialog');
    const preview = devices.getByLabel('پیش‌نمایش دوربین');
    await devices.getByRole('button', { name: 'آزمایش دوربین' }).click();
    await expect.poll(() => preview.evaluate(video => video.videoWidth)).toBeGreaterThan(0);
    await preview.evaluate(video => { window.testPreviewStream = video.srcObject; });
    await devices.getByRole('button', { name: 'آزمایش میکروفون' }).click();
    await expect(devices.locator('meter')).toBeVisible();
    await devices.getByRole('button', { name: 'بستن', exact: true }).click();
    await expect.poll(() => instructor.evaluate(() => window.testPreviewStream.active)).toBe(false);

    const participant = await guest.newPage();
    await participant.goto(instructor.url());
    await participant.getByLabel('نام نمایشی').fill('مهمان آزمایشی');
    await participant.getByRole('button', { name: 'ورود به کلاس' }).click();
    await expect(participant.locator('#status')).toHaveText('در انتظار مدرس');
    await expect(participant.locator('#lesson-media')).toBeHidden();

    const room = '/api/classes/' + new URL(instructor.url()).pathname.split('/').at(-1);
    const post = (page, path, generation) => page.request.post(room + path, {
      headers: { Origin: baseURL },
      data: { generation },
    });
    expect((await post(participant, '/media', 'waiting')).status()).toBe(409);
    await instructor.getByRole('button', { name: 'شروع جلسه' }).click();
    for (const page of [instructor, participant]) {
      await expect(page.locator('#media-status')).toHaveText('صدا و تصویر متصل است.');
    }
    const state = await (await participant.request.get(room)).json();
    expect((await post(participant, '/media/microphone', state.generation)).status()).toBe(403);
    await expect(participant.locator('#media-microphone')).toBeHidden();
    await expect(participant.locator('#media-camera')).toBeHidden();
    await expect(participant.locator('#media-screen')).toBeHidden();

    await instructor.getByRole('button', { name: 'روشن کردن میکروفون' }).click();
    await expect.poll(() => inboundAudioEnergy(participant)).toBeGreaterThan(0);
    await instructor.getByRole('button', { name: 'روشن کردن دوربین' }).click();
    const camera = participant.locator('#media-preview-camera');
    await expect(camera).toBeVisible();
    await expect.poll(() => videoFrames(camera)).toBeGreaterThan(0);
    await participant.getByRole('button', { name: 'فقط صدا' }).click();
    await expect(camera).toBeHidden();
    await expect(participant.getByText('حالت فقط صدا فعال است.')).toBeVisible();
    await participant.getByRole('button', { name: 'فقط صدا' }).click();
    await expect(camera).toBeVisible();

    const slide = await teacher.newPage();
    await slide.route('**/synthetic-slide', route => route.fulfill({
      contentType: 'text/html',
      body: '<!doctype html><title>Classroom synthetic presentation</title><body style="margin:0;background:#e53524;color:white"><h1>Classroom test slide</h1></body>',
    }));
    await slide.goto('/synthetic-slide');
    await instructor.bringToFront();
    await instructor.getByRole('button', { name: 'اشتراک صفحه' }).click();
    const presentation = participant.locator('#media-preview-screen');
    await expect(presentation).toBeVisible();
    await expect.poll(() => presentedColor(presentation)).toMatchObject({ matches: true });

    await participant.getByRole('button', { name: 'درخواست نوبت', exact: true }).click();
    await instructor.getByRole('button', { name: 'دادن نوبت' }).click();
    await expect(participant.getByRole('button', { name: 'روشن کردن میکروفون' })).toBeVisible();
    await expect(instructor.locator('#media-audio audio')).toHaveCount(0);
    await participant.getByRole('button', { name: 'روشن کردن میکروفون' }).click();
    await expect.poll(() => inboundAudioEnergy(instructor)).toBeGreaterThan(0);
    await instructor.getByRole('button', { name: 'پایان نوبت' }).click();
    await expect(instructor.locator('#media-audio audio')).toHaveCount(0);
    await expect.poll(async () => (await (await participant.request.get(room)).json()).speaking).toBe(false);
    await expect.poll(() => participant.locator('#media-microphone').isVisible()).toBe(false);
    expect((await post(participant, '/media/microphone', state.generation)).status()).toBe(403);

    await instructor.getByRole('button', { name: 'توقف اشتراک صفحه' }).click();
    await expect(presentation).toBeHidden();
    await participant.reload();
    await expect(participant.locator('#media-status')).toHaveText('صدا و تصویر متصل است.');
    await expect.poll(() => videoFrames(camera)).toBeGreaterThan(0);

    await instructor.getByRole('button', { name: 'پایان برای همه' }).click();
    await instructor.getByRole('dialog').getByRole('button', { name: 'پایان جلسه برای همه' }).click();
    await expect(participant.getByText('جلسه پایان یافت.')).toBeVisible();
    await expect(participant.locator('#lesson-media')).toBeHidden();
    expect((await post(participant, '/media', state.generation)).status()).toBe(403);
  } finally {
    await guest.close();
    await teacher.close();
  }
});
