import { expect, type Page, test } from '@playwright/test';
import { bergabung, daftar, hari, masukkan, tambahProperti, tautan, tidakMelebar } from './bantu';

const buka = (page: Page) => page.getByRole('link', { name: 'Asisten', exact: true }).click();
const percakapan = (page: Page) => page.getByRole('log', { name: 'Percakapan' });

test('asisten menjawab, menyorot kamar, dan hanya menyala dengan persetujuan owner', async ({
  page,
  browser,
  isMobile,
}) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');
  if (isMobile) await penghuni.setViewportSize({ width: 360, height: 740 });

  // Sebelum disetujui, hanya pertanyaan cepat yang berjalan.
  await buka(penghuni);
  await expect(penghuni.getByText('owner perlu menyalakan asisten AI dulu')).toBeVisible();
  await penghuni.getByRole('button', { name: 'Berapa tagihan saya?' }).click();
  await expect(percakapan(penghuni)).toContainText('Tunggakannya Rp');
  expect(await tidakMelebar(penghuni)).toBe(true);

  await buka(page);
  await expect(page.getByLabel('Pertanyaan', { exact: true })).toHaveCount(0);
  await expect(page.getByText('Masa uji: memakai versi gratis')).toBeVisible();
  const nyalakan = page.getByRole('button', { name: 'Nyalakan asisten AI' });
  await expect(nyalakan).toBeDisabled();
  await page.getByRole('checkbox', { name: /Saya setuju/ }).check();
  await nyalakan.click();

  await expect(page.getByText('jangan menulis data pribadi')).toBeVisible();

  // Jawabannya tampil sedikit demi sedikit, dengan nama asli hanya di kartunya.
  await page.getByLabel('Pertanyaan', { exact: true }).fill('Siapa yang menunggak?');
  await page.getByRole('button', { name: 'Tanya', exact: true }).click();
  await expect(percakapan(page)).toContainText('Satu penghuni menunggak,');
  await expect(percakapan(page)).not.toContainText('yaitu penghuni kamar 101');
  await expect(percakapan(page)).toContainText('yaitu penghuni kamar 101.');
  await expect(page.getByRole('article', { name: 'Tagihan' })).toContainText('101 · Sari Dewi');
  await expect(page.getByText('Sisa kuota kos ini 99 dari 100')).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);

  // Sorotan bertahan saat pengguna memilih kamar lain, dan percakapannya masih ada saat kembali.
  await page.getByRole('link', { name: 'Lihat kamar 101 di 3D' }).click();
  await expect(page.getByText('hanya kamar dari asisten: 101')).toBeVisible();
  await page.getByRole('region', { name: 'Daftar kamar' }).getByRole('link', { name: /^102/ }).click();
  await expect(page.getByRole('heading', { name: 'Kamar 102' })).toBeVisible();
  await expect(page.getByText('hanya kamar dari asisten: 101')).toBeVisible();
  await page.getByRole('link', { name: 'Warnai semua kamar' }).click();
  await expect(page.getByText('hanya kamar dari asisten')).toHaveCount(0);
  await buka(page);
  await expect(percakapan(page)).toContainText('yaitu penghuni kamar 101.');

  // Jawaban yang dihentikan tidak menggantung.
  await page.getByLabel('Pertanyaan', { exact: true }).fill('Sekali lagi');
  await page.getByLabel('Pertanyaan', { exact: true }).press('Enter');
  await expect(percakapan(page).getByRole('status')).toBeVisible();
  await page.getByRole('button', { name: 'Berhenti' }).click();
  await expect(percakapan(page)).toContainText('Jawaban dihentikan.');

  // Penghuni sekarang bisa menulis pertanyaan, dan berhenti bisa begitu owner mematikannya.
  await penghuni.reload();
  await expect(penghuni.getByLabel('Pertanyaan', { exact: true })).toBeVisible();
  await expect(penghuni.getByRole('button', { name: 'Matikan asisten AI' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Matikan asisten AI' }).click();
  await expect(page.getByRole('button', { name: 'Nyalakan asisten AI' })).toBeVisible();
  await penghuni.getByLabel('Pertanyaan', { exact: true }).fill('Halo');
  await penghuni.getByRole('button', { name: 'Tanya', exact: true }).click();
  await expect(percakapan(penghuni)).toContainText('Owner belum menyalakan asisten AI.');
});
