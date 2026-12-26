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
  await expect(page.getByText('Berjalan', { exact: true })).toBeVisible();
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

test('kamar 3D tergambar tanpa disentuh, lalu bereaksi saat diklik', async ({ page }) => {
  await page.goto('/gaya/3d');
  const kanvas = page.locator('canvas');
  await expect(kanvas).toBeVisible();

  // Gambar kosong hanya punya satu warna.
  const jumlahWarna = async () => {
    const png = (await kanvas.screenshot()).toString('base64');
    return page.evaluate(async (isi) => {
      const gambar = await createImageBitmap(await (await fetch(`data:image/png;base64,${isi}`)).blob());
      const papan = new OffscreenCanvas(gambar.width, gambar.height).getContext('2d');
      if (!papan) throw new Error('kanvas 2D tidak tersedia');
      papan.drawImage(gambar, 0, 0);
      return new Set(new Uint32Array(papan.getImageData(0, 0, gambar.width, gambar.height).data.buffer)).size;
    }, png);
  };
  await expect.poll(jumlahWarna).toBeGreaterThan(4);

  await expect(page.getByText('Lunas', { exact: true })).toBeVisible();
  const kotak = await kanvas.boundingBox();
  if (!kotak) throw new Error('kanvas tidak punya ukuran');
  await kanvas.click({ position: { x: kotak.width / 2, y: kotak.height * 0.66 } });
  await expect(page.getByText('Segera jatuh tempo')).toBeVisible();
});

test('alamat yang salah dijelaskan dalam bahasa Indonesia', async ({ page }) => {
  const jawaban = await page.goto('/tidak-ada');
  expect(jawaban?.status()).toBe(404);
  await expect(page.getByText('Halaman tidak ditemukan')).toBeVisible();
});
