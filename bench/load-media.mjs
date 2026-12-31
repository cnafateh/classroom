import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { chromium } from '@playwright/test';

const origin = process.env.CLASSROOM_TEST_URL;
const sampleDir = process.env.CLASSROOM_LOAD_DIR;
const seconds = Number(process.env.CLASSROOM_LOAD_SECONDS);
const guests = Number(process.env.CLASSROOM_LOAD_GUESTS);
const joinBatch = Number(process.env.CLASSROOM_LOAD_JOIN_BATCH);
assert.ok(origin && sampleDir && process.env.CLASSROOM_TEST_PASSWORD);
assert.ok(Number.isInteger(seconds) && seconds >= 20 && seconds <= 900);
assert.ok(Number.isInteger(guests) && guests >= 1 && guests <= 19);
assert.ok(Number.isInteger(joinBatch) && joinBatch >= 1 && joinBatch <= 19);

const viewport = { width: 1280, height: 960 };
const stateText = 'صدا و تصویر متصل است.';
const presentationTitle = 'Classroom load test presentation';
const launchOptions = {
  executablePath: process.env.CLASSROOM_TEST_BROWSER,
  channel: process.env.CLASSROOM_TEST_BROWSER ? undefined : 'chromium',
  headless: process.env.CLASSROOM_TEST_HEADLESS === 'true',
};

function instrument() {
  performance.setResourceTimingBufferSize(1024);
  const Standard = window.RTCPeerConnection;
  window.loadPeerConnections = [];
  window.RTCPeerConnection = class extends Standard {
    constructor(...args) {
      super(...args);
      window.loadPeerConnections.push(this);
    }
  };
}

function observedPresentation() {
  const screen = document.querySelector('#media-preview-screen video');
  const camera = document.querySelector('#media-preview-camera video');
  const audio = document.querySelector('#media-audio audio');
  if (!screen?.videoWidth || !camera?.videoWidth || !audio?.srcObject) return false;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 1;
  const ctx = canvas.getContext('2d');
  ctx.drawImage(screen, screen.videoWidth / 2, screen.videoHeight / 2, 1, 1, 0, 0, 1, 1);
  const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
  return r > 165 && g < 120 && b < 120;
}

function readPeerStats() {
  return (async () => {
    const selectors = {
      microphone: '#media-audio audio',
      camera: '#media-preview-camera video',
      screen: '#media-preview-screen video',
    };
    const trackIds = Object.fromEntries(Object.entries(selectors).map(([name, selector]) => [
      name, document.querySelector(selector)?.srcObject?.getTracks()[0]?.id,
    ]));
    const tracks = {};
    const outbound = [];
    const transports = [];
    for (const [index, connection] of window.loadPeerConnections.entries()) {
      if (connection.connectionState === 'closed') continue;
      const report = await connection.getStats();
      const selectedPairs = new Set();
      for (const metric of report.values()) {
        if (metric.type === 'transport' && metric.selectedCandidatePairId) {
          selectedPairs.add(metric.selectedCandidatePairId);
        }
        if (metric.type === 'inbound-rtp') {
          const source = Object.keys(trackIds).find(name =>
            trackIds[name] && trackIds[name] === metric.trackIdentifier);
          if (!source) continue;
          tracks[source] = {
            id: metric.id,
            bytes: metric.bytesReceived,
            packets: metric.packetsReceived,
            lost: metric.packetsLost,
            frames: metric.framesDecoded,
            dropped: metric.framesDropped,
            freezes: metric.freezeCount,
            audioEnergy: metric.totalAudioEnergy,
            width: metric.frameWidth,
            height: metric.frameHeight,
          };
        }
        if (metric.type === 'outbound-rtp' && metric.bytesSent > 0) {
          outbound.push({
            id: metric.id,
            kind: metric.kind,
            width: metric.frameWidth,
            height: metric.frameHeight,
            fps: metric.framesPerSecond,
            qualityLimit: metric.qualityLimitationReason,
            bytes: metric.bytesSent,
          });
        }
      }
      for (const id of selectedPairs) {
        const pair = report.get(id);
        if (!pair) continue;
        transports.push({
          id: index + ':' + id,
          sent: pair.bytesSent,
          received: pair.bytesReceived,
          protocol: report.get(pair.localCandidateId)?.protocol,
        });
      }
    }
    const resources = performance.getEntriesByType('resource');
    const sdk = resources.find(resource => new URL(resource.name).pathname.startsWith('/vendor/livekit-client-'));
    return {
      tracks, transports, outbound,
      httpBytes: resources.reduce((total, resource) => total + resource.transferSize, 0),
      sdk: sdk && { bytes: sdk.encodedBodySize, durationMs: sdk.duration },
    };
  })();
}

function measure(page) {
  return page.evaluate(readPeerStats);
}

async function prepareGuest(browser, address, index) {
  // Grant the test device permission for local ICE gathering on Windows.
  // The browser still joins as a listener using the real guest application.
  const context = await browser.newContext({ baseURL: origin, viewport, permissions: ['microphone'] });
  await context.addInitScript(instrument);
  const page = await context.newPage();
  await page.goto(address);
  await page.getByLabel('نام نمایشی').fill('مهمان آزمون ' + (index + 1));
  return page;
}

async function sampleAll(instructor, participants) {
  const time = Date.now();
  const [teacher, ...clients] = await Promise.all([instructor, ...participants].map(measure));
  return { time, teacher, guests: clients };
}

function verifyDelivery(samples) {
  const first = samples[0];
  const last = samples.at(-1);
  const received = { microphone: 0, camera: 0, screen: 0 };
  for (const [index, guest] of last.guests.entries()) {
    for (const source of Object.keys(received)) {
      const base = first.guests[index].tracks[source];
      const now = guest.tracks[source];
      if (!base || !now || now.id !== base.id || now.bytes <= base.bytes) continue;
      if (source === 'microphone' && now.audioEnergy <= base.audioEnergy) continue;
      if (source !== 'microphone' && now.frames <= base.frames) continue;
      received[source]++;
    }
  }
  return received;
}

const browserArgs = ['--autoplay-policy=no-user-gesture-required', '--mute-audio'];
const browser = await chromium.launch({
  ...launchOptions,
  args: [...browserArgs, '--use-fake-device-for-media-stream',
    '--auto-select-tab-capture-source-by-title=' + presentationTitle],
});
try {
  const teacher = await browser.newContext({ baseURL: origin, viewport, permissions: ['microphone', 'camera'] });
  await teacher.addInitScript(instrument);
  const instructor = await teacher.newPage();
  await instructor.goto('/');
  await instructor.getByLabel('نام کاربری').fill(process.env.CLASSROOM_TEST_TEACHER || 'teacher-ci');
  await instructor.getByLabel('رمز عبور').fill(process.env.CLASSROOM_TEST_PASSWORD);
  await instructor.getByRole('button', { name: 'ورود', exact: true }).click();
  await instructor.getByLabel('عنوان کلاس').fill('آزمون بار رسانه');
  await instructor.getByRole('button', { name: 'ساخت کلاس' }).click();
  await instructor.getByRole('heading', { name: 'آزمون بار رسانه' }).waitFor();
  const address = instructor.url();

  const participants = [];
  for (let start = 0; start < guests; start += 5) {
    const batch = Array.from({ length: Math.min(5, guests - start) }, (_, offset) =>
      prepareGuest(browser, address, start + offset));
    participants.push(...await Promise.all(batch));
  }
  console.log(`${participants.length} guest browsers are ready to join.`);

  const slide = await teacher.newPage();
  await slide.route('**/load-test-slide', route => route.fulfill({
    contentType: 'text/html',
    body: `<!doctype html><title>${presentationTitle}</title>
      <style>
        body{margin:0;background:#e53524;color:white;font:36px system-ui}
        h1{margin:42px}
        section{margin:42px;display:grid;gap:16px;width:42%}
        span{height:21px;background:#ffd166;animation:pulse 2s alternate infinite}
        span:nth-child(even){animation-delay:-1s}
        @keyframes pulse{from{width:20%}to{width:100%}}
      </style>
      <h1>Classroom load test slide</h1><section><span></span><span></span><span></span><span></span></section>`,
  }));
  await slide.goto('/load-test-slide');

  await instructor.bringToFront();
  await instructor.getByRole('button', { name: 'شروع جلسه' }).click();
  const waitConnected = page => page.waitForFunction(expected =>
    document.querySelector('#media-status')?.textContent === expected,
  stateText, { timeout: 30_000, polling: 250 });
  await waitConnected(instructor);
  console.log('The teacher is connected.');

  const joinMs = [];
  try {
    for (let index = 0; index < guests; index += joinBatch) {
      const wave = participants.slice(index, index + joinBatch);
      const delays = await Promise.all(wave.map(async page => {
        const start = Date.now();
        await page.getByRole('button', { name: 'ورود به کلاس' }).click();
        await waitConnected(page);
        return Date.now() - start;
      }));
      joinMs.push(...delays);
      console.log(`${joinMs.length}/${guests} guests connected.`);
    }
  } catch (error) {
    const statuses = await Promise.allSettled(participants.map(page => page.evaluate(() =>
      ['#status', '#media-status', '#feedback'].map(selector => document.querySelector(selector)?.textContent))));
    console.error('Browser connection states:', statuses.map(status => status.value || 'closed'));
    throw error;
  }
  console.log(`All ${guests + 1} participants reached media signaling.`);

  await instructor.bringToFront();
  await instructor.getByRole('button', { name: 'روشن کردن میکروفون' }).click();
  await instructor.getByRole('button', { name: 'روشن کردن دوربین' }).click();
  await instructor.getByRole('button', { name: 'اشتراک صفحه' }).click();
  await Promise.all(participants.map(page =>
    page.waitForFunction(observedPresentation, undefined, { timeout: 45_000, polling: 500 })));
  console.log(`All ${guests} guests see the camera and actual presentation tab. Warming up for 15 seconds.`);
  await delay(15_000);

  const samples = [await sampleAll(instructor, participants)];
  const measureFrom = samples[0].time;
  console.log(`Measuring steady media for ${seconds} seconds.`);
  for (let offset = 5; offset <= seconds; offset += 5) {
    await delay(Math.max(0, measureFrom + offset * 1000 - Date.now()));
    samples.push(await sampleAll(instructor, participants));
  }
  if (seconds % 5 !== 0) {
    await delay(Math.max(0, measureFrom + seconds * 1000 - Date.now()));
    samples.push(await sampleAll(instructor, participants));
  }
  const delivery = verifyDelivery(samples);
  await writeFile(join(sampleDir, 'webrtc.json'), JSON.stringify({
    browser: browser.version(), guestCount: guests, joinBatch, joinMs, measureFrom, measureTo: samples.at(-1).time,
    delivery, samples,
  }, null, 2));
  assert.deepEqual(delivery, { microphone: guests, camera: guests, screen: guests });
  assert.ok(samples.every(sample => sample.guests.every(guest => guest.outbound.length === 0)),
    'No listening guest may send an RTP media track.');
  console.log(`Verified fresh microphone audio and decoded camera and screen frames at ${guests}/${guests} guests.`);

  await instructor.getByRole('button', { name: 'پایان برای همه' }).click();
  await instructor.getByRole('dialog').getByRole('button', { name: 'پایان جلسه برای همه' }).click();
  await Promise.all(participants.map(page =>
    page.getByText('جلسه پایان یافت.', { exact: true }).waitFor({ timeout: 30_000 })));
} finally {
  await browser.close();
}
