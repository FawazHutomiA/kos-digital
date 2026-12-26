import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  forbidOnly: Boolean(process.env.CI),
  workers: 2,
  reporter: process.env.CI ? 'github' : 'list',
  use: {
    baseURL: 'http://localhost:3100',
    locale: 'id-ID',
    trace: 'retain-on-failure',
    // Isi untuk memakai Chromium yang sudah ada tanpa mengunduh lagi.
    launchOptions: { executablePath: process.env.CHROMIUM || undefined },
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'hp', use: { ...devices['Pixel 7'] } },
  ],
  // Perintah yang sama dengan yang dipakai sehari-hari.
  webServer: {
    command: 'node ../../scripts/dev.mjs',
    url: 'http://localhost:3100/api/v1/status',
    reuseExistingServer: !process.env.CI,
    timeout: 600_000,
    gracefulShutdown: { signal: 'SIGTERM', timeout: 10_000 },
  },
});
