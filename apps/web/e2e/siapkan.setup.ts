import { expect, test } from '@playwright/test';

/**
 * Server pengembangan baru menyusun halaman saat pertama dibuka. Di sini semuanya dibuka sekali,
 * supaya uji pertama tidak menghabiskan waktunya untuk menunggu penyusunan itu.
 */
test('siapkan halaman', async ({ page, request }) => {
  test.setTimeout(240_000);
  const properti = '/kos/a/properti/b';
  for (const alamat of [
    '/daftar',
    '/masuk',
    '/undangan',
    '/akun',
    '/status',
    '/gaya',
    '/kos',
    '/kos/a',
    '/kos/a/anggota',
    '/kos/a/kotak-masuk',
    '/kos/a/laporan',
    '/kos/a/langganan',
    '/admin',
    '/kos/a/pengumuman',
    '/kos/a/tagihan',
    '/kos/a/undangan',
    '/kos/a/riwayat',
    '/kos/a/properti/baru',
    properti,
    `${properti}/impor`,
    `${properti}/tipe`,
    `${properti}/pengaturan`,
    `${properti}/bangunan`,
    `${properti}/kamar/c`,
  ]) {
    expect((await request.get(alamat, { timeout: 60_000 })).status(), alamat).toBe(200);
  }
  await page.goto('/uji-3d');
  await expect(page.locator('canvas')).toBeVisible({ timeout: 60_000 });
});
