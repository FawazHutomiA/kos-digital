import { expect, type Page, test } from '@playwright/test';

const tidakMelebar = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth);

test('status dibaca dari PostgreSQL lewat API', async ({ page, request }) => {
  const jadwal = await request.get('/api/v1/cron/harian', {
    headers: { authorization: `Bearer ${process.env.CRON_SECRET}` },
  });
  expect(jadwal.status()).toBe(204);
  await page.goto('/status');
  await expect(page.getByText(/^PostgreSQL \d+/)).toBeVisible();
  // Jadwal harian dan cadangan harian.
  await expect(page.getByText('Berjalan', { exact: true })).toHaveCount(2);
  expect(await tidakMelebar(page)).toBe(true);
});

test('saat API terganggu, data lama tetap ada dan bisa dicoba lagi', async ({ page }) => {
  await page.clock.install();
  await page.goto('/status');
  await expect(page.getByText(/^PostgreSQL \d+/)).toBeVisible();

  const pesan = 'Layanan sedang terganggu. Coba lagi sebentar lagi.';
  await page.route('**/api/v1/status', (r) => r.fulfill({ status: 503, json: { kode: 'layanan_terganggu', pesan } }));
  const peringatan = page.getByRole('alert').filter({ hasText: pesan });
  await expect(async () => {
    await page.clock.runFor(5_000);
    await expect(peringatan).toBeVisible({ timeout: 500 });
  }).toPass();
  await expect(page.getByText(/^PostgreSQL \d+/)).toBeVisible();

  await page.unroute('**/api/v1/status');
  await page.getByRole('button', { name: 'Coba lagi' }).click();
  await expect(peringatan).toBeHidden();
});

test('formulir menjelaskan isian yang salah', async ({ page }) => {
  await page.goto('/gaya');
  expect(await tidakMelebar(page)).toBe(true);
  const nomor = page.getByLabel('Nomor kamar');
  await nomor.fill('kamar 102');
  await page.getByLabel('Harga per bulan').fill('gratis');
  await page.getByRole('button', { name: 'Periksa isian' }).click();
  await expect(nomor).toHaveAttribute('aria-invalid', 'true');
  await expect(nomor).toHaveAccessibleDescription('Isi 1–6 huruf, angka, atau tanda hubung.');
  await expect(page.getByText('Isi harga dengan angka.')).toBeVisible();

  await nomor.fill('A-1');
  await page.getByLabel('Harga per bulan').fill('1500000');
  await page.getByRole('button', { name: 'Periksa isian' }).click();
  await expect(page.getByText('Kamar A-1, Rp1.500.000 per bulan.')).toBeVisible();
});

test('alamat yang salah dijelaskan dalam bahasa Indonesia', async ({ page }) => {
  const jawaban = await page.goto('/tidak-ada');
  expect(jawaban?.status()).toBe(404);
  await expect(page.getByText('Halaman tidak ditemukan')).toBeVisible();
});

test('halaman hanya boleh memuat isi dari domainnya sendiri', async ({ page, request }) => {
  const ditolak: string[] = [];
  page.on('console', (m) => {
    if (/Content Security Policy/i.test(m.text())) ditolak.push(m.text());
  });
  const jawaban = await page.goto('/');
  const kepala = jawaban?.headers() ?? {};
  expect(kepala['content-security-policy']).toContain("frame-ancestors 'none'");
  expect(kepala['strict-transport-security']).toContain('max-age=');
  expect(kepala['x-content-type-options']).toBe('nosniff');
  expect((await request.get('/api/v1/hidup')).headers()['x-content-type-options']).toBe('nosniff');
  await page.goto('/uji-3d');
  await expect(page.locator('canvas').first()).toBeVisible();
  expect(ditolak).toEqual([]);
});
