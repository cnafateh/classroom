import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests/media',
  timeout: 90_000,
  expect: { timeout: 12_000 },
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  use: {
    ...devices['Desktop Chrome'],
    baseURL: process.env.CLASSROOM_TEST_URL || 'http://127.0.0.1:3120',
    headless: process.env.CLASSROOM_TEST_HEADLESS === 'true',
    launchOptions: {
      executablePath: process.env.CLASSROOM_TEST_BROWSER,
      // Fake camera and mic inputs leave the display picker free to select the real test tab.
      args: [
        '--use-fake-device-for-media-stream',
        '--autoplay-policy=no-user-gesture-required',
        '--auto-select-tab-capture-source-by-title=Classroom synthetic presentation',
      ],
    },
  },
});
