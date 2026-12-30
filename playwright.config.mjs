import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests/browser',
  timeout: 45_000,
  expect: { timeout: 10_000 },
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  use: { baseURL: process.env.CLASSROOM_TEST_URL || 'http://127.0.0.1:3100' },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'narrow-phone', use: { ...devices['Pixel 7'], viewport: { width: 320, height: 700 } } },
    { name: 'mobile-safari', use: { ...devices['iPhone 13'], defaultBrowserType: 'webkit' } },
  ],
});
