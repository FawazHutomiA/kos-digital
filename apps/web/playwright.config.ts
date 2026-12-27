import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { defineConfig, devices } from '@playwright/test';

// Uji browser menulis data, jadi hanya boleh memakai database sementara.
const server = process.env.DATABASE_URL ? new URL(process.env.DATABASE_URL).hostname : '';
if (!['127.0.0.1', 'localhost'].includes(server)) {
  throw new Error(
    'Uji browser ditolak: DATABASE_URL harus database sementara di komputer yang sama, bukan production.',
  );
}

/** Kunci palsu ke server tiruan, supaya uji tidak pernah memakai AI yang berbayar. */
const GEMINI_TIRUAN = { GEMINI_API_KEY: 'uji', GEMINI_MODEL: '', GEMINI_UJI: 'http://127.0.0.1:3199/gemini' };

/** Midtrans tiruan. Kunci enkripsinya hanya untuk database sementara. */
const MIDTRANS_TIRUAN = {
  KUNCI_PEMBAYARAN: '0f'.repeat(32),
  MIDTRANS_UJI: 'http://127.0.0.1:3199/midtrans',
  // Tanpa ini alamat kembalinya adalah production.
  ALAMAT_WEB: 'http://localhost:3100',
};

export default defineConfig({
  testDir: './e2e',
  globalSetup: './e2e/push-tiruan.ts',
  forbidOnly: Boolean(process.env.CI),
  workers: 2,
  // Mesin CI jauh lebih lambat dan menggambar 3D tanpa kartu grafis. Kelancaran 3D diukur di /uji-3d, bukan di sini.
  timeout: 90_000,
  expect: { timeout: 15_000 },
  reporter: process.env.CI ? 'github' : 'list',
  use: {
    baseURL: 'http://localhost:3100',
    locale: 'id-ID',
    trace: 'retain-on-failure',
    // Isi untuk memakai Chromium yang sudah ada tanpa mengunduh lagi.
    launchOptions: { executablePath: process.env.CHROMIUM || undefined },
  },
  projects: [
    { name: 'siapkan', testMatch: /siapkan\.setup\.ts/ },
    { name: 'desktop', use: { ...devices['Desktop Chrome'] }, dependencies: ['siapkan'] },
    { name: 'hp', use: { ...devices['Pixel 7'] }, dependencies: ['siapkan'] },
  ],
  // Perintah yang sama dengan yang dipakai sehari-hari.
  webServer: {
    command: 'node ../../scripts/dev.mjs',
    url: 'http://localhost:3100/api/v1/status',
    // Server yang sudah menyala bisa saja tersambung ke production.
    // Bukti transfer dan cadangan disimpan di komputer yang sama selama uji.
    env: {
      BERKAS_FOLDER: join(tmpdir(), 'tom-kos-uji'),
      PUSH_UJI: 'http://127.0.0.1:3199',
      ...GEMINI_TIRUAN,
      ...MIDTRANS_TIRUAN,
    },
    reuseExistingServer: false,
    timeout: 600_000,
    gracefulShutdown: { signal: 'SIGTERM', timeout: 10_000 },
  },
});
