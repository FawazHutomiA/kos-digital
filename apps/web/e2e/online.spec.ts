import { expect, type Page, test } from '@playwright/test';
import {
  bergabung,
  daftar,
  hari,
  masukkan,
  menu,
  nyalakanDuaLangkah,
  tambahProperti,
  tautan,
  tidakMelebar,
} from './bantu';

async function sambungkan(page: Page, kunci: string) {
  await page.getByLabel('Server key').fill(kunci);
  await page.getByRole('button', { name: 'Sambungkan' }).click();
}

/** Kos dengan satu penghuni yang menunggak, dan owner yang sudah memakai dua langkah. */
async function siapkan(page: Page) {
  await daftar(page);
  const kos = new URL(page.url()).pathname;
  await page.goto('/akun');
  await nyalakanDuaLangkah(page);
  await page.goto(kos);
  await tambahProperti(page, 'Melati');
  await masukkan(page, '101', 'Sari Dewi', hari(-1));
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  return { kos, undangan: await tautan(page) };
}

test('owner menyambungkan Midtrans dan mencobanya tanpa mengubah pembukuan', async ({ page }) => {
  test.slow();
  await daftar(page);
  const kos = new URL(page.url()).pathname;
  await page.goto(`${kos}/tagihan`);
  await page.getByRole('link', { name: 'Atur pembayaran online' }).click();
  // Tujuan uang sewa hanya bisa diatur setelah verifikasi dua langkah menyala.
  await page.getByText('nyalakan dulu verifikasi dua langkah').getByRole('link', { name: 'halaman Akun' }).click();
  await nyalakanDuaLangkah(page);
  await page.goto(`${kos}/pembayaran-online`);
  expect(await tidakMelebar(page)).toBe(true);
  await sambungkan(page, 'Mid-client-bukan-yang-ini');
  await expect(page.getByLabel('Server key')).toHaveAccessibleDescription(
    'Itu client key. Salin yang bernama server key.',
  );
  await sambungkan(page, 'kunci-yang-tidak-dikenal');
  await expect(page.getByLabel('Server key')).toHaveAccessibleDescription('Midtrans tidak mengenal server key ini.');
  await sambungkan(page, 'SB-Mid-server-percobaan-5678');
  await expect(page.getByText('Akun percobaan tersambung, berakhiran 5678')).toBeVisible();

  await page.getByRole('button', { name: 'Coba bayar Rp10.000' }).click();
  await page.getByRole('link', { name: 'Bayar dengan QRIS' }).click();
  await expect(page.getByText('Percobaan Rp10.000 sudah diterima.')).toBeVisible();
  await page.getByRole('button', { name: 'Tutup' }).click();
  await expect(page.getByText('Percobaan Rp10.000')).toHaveCount(0);
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('button', { name: 'Lepaskan' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Lepaskan' }).click();
  await expect(page.getByLabel('Server key')).toBeVisible();
  await menu(page, 'Riwayat').click();
  await expect(page.getByText('melepaskan akun Midtrans')).toBeVisible();
});

test('penghuni membayar online, lalu sebagian uangnya dikembalikan', async ({ page, browser }) => {
  test.slow();
  const { kos, undangan } = await siapkan(page);
  const kontrak = new URL(page.url()).pathname;
  const penghuni = await bergabung(browser, undangan, 'Sari');
  await menu(penghuni, 'Tagihan').click();
  const bayar = penghuni.getByRole('button', { name: 'Bayar online' });
  await expect(penghuni.getByRole('button', { name: 'Kirim bukti transfer' })).toBeVisible();
  await expect(bayar).toHaveCount(0);

  await page.goto(`${kos}/pembayaran-online`);
  await sambungkan(page, 'Mid-server-sungguhan-1234');
  await expect(page.getByText('Akun Midtrans tersambung, berakhiran 1234')).toBeVisible();

  // Virtual account dibuat dulu, dibayar belakangan.
  await penghuni.reload();
  await bayar.click();
  await expect(penghuni.getByLabel('Jumlah (rupiah)')).toHaveValue('1.500.000');
  await penghuni.getByLabel('Jumlah (rupiah)').fill('5.000');
  await penghuni.getByRole('button', { name: 'Lanjut ke Midtrans' }).click();
  await expect(penghuni.getByLabel('Jumlah (rupiah)')).toHaveAttribute('aria-invalid', 'true');
  await penghuni.getByLabel('Jumlah (rupiah)').fill('1.500.000');
  await penghuni.getByRole('button', { name: 'Lanjut ke Midtrans' }).click();
  await penghuni.getByRole('link', { name: 'Pakai virtual account' }).click();
  await expect(penghuni.getByText('Pembayaran Rp1.500.000 belum diterima.')).toBeVisible();
  expect(await tidakMelebar(penghuni)).toBe(true);
  await penghuni.getByRole('button', { name: 'Tutup' }).click();
  await penghuni.getByRole('button', { name: 'Saya sudah bayar' }).click();
  await expect(penghuni.getByText('Midtrans belum menerima uangnya.')).toBeVisible();
  await penghuni.getByRole('link', { name: 'Lanjutkan pembayaran' }).click();
  await penghuni.getByRole('link', { name: 'Bayar dengan QRIS' }).click();
  await expect(penghuni.getByText('Pembayaran Rp1.500.000 sudah diterima.')).toBeVisible();
  await expect(penghuni.getByText(/^Kuitansi KW-/)).toHaveCount(1);
  await expect(penghuni.getByText('Online lewat QRIS')).toBeVisible();

  await page.goto(kontrak);
  const buku = page.getByRole('region', { name: /^Tagihan / });
  await expect(buku.getByText('Online lewat QRIS')).toBeVisible();
  await expect(buku.getByRole('button', { name: 'Batalkan', exact: true })).toHaveCount(0);
  await buku.getByRole('button', { name: 'Kembalikan uang' }).click();
  await buku.getByLabel('Jumlah (rupiah)').fill('250.000');
  await buku.getByLabel('Alasan').fill('Kamar bocor seminggu');
  await buku.getByRole('button', { name: 'Kembalikan sekarang' }).click();
  await expect(buku.getByText(/^Dikembalikan Rp250\.000.* lewat Midtrans: Kamar bocor seminggu$/)).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);
  await menu(page, 'Laporan').click();
  await expect(page.getByText('Online Rp1.250.000')).toBeVisible();
});

test('uang yang jumlahnya berbeda tidak dicatat dan muncul untuk diperiksa', async ({ page, browser }) => {
  test.slow();
  const { kos, undangan } = await siapkan(page);
  await page.goto(`${kos}/pembayaran-online`);
  await sambungkan(page, 'Mid-server-sungguhan-1234');
  await expect(page.getByText('Akun Midtrans tersambung')).toBeVisible();
  const penghuni = await bergabung(browser, undangan, 'Sari');
  await menu(penghuni, 'Tagihan').click();
  await penghuni.getByRole('button', { name: 'Bayar online' }).click();
  await penghuni.getByRole('button', { name: 'Lanjut ke Midtrans' }).click();
  await penghuni.getByRole('link', { name: 'Bayar separuh' }).click();
  await expect(penghuni.getByText(/^Pembayaran Rp1\.500\.000 /)).toBeVisible();
  await expect(penghuni.getByText(/^Kuitansi KW-/)).toHaveCount(0);

  const periksa = page.getByRole('region', { name: 'Perlu diperiksa' });
  await expect(async () => {
    await page.reload();
    await expect(periksa).toContainText('Diminta Rp1.500.000, tetapi Midtrans menerima Rp750.000.', { timeout: 3000 });
  }).toPass();
  expect(await tidakMelebar(page)).toBe(true);
  await periksa.getByRole('button', { name: 'Tandai beres' }).click();
  await expect(periksa).toHaveCount(0);
});
