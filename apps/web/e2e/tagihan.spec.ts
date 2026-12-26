import { expect, type Page, test } from '@playwright/test';
import { bergabung, daftar, masukkan, menu, tambahProperti, tautan, tidakMelebar } from './bantu';

/** Tanggal di WIB, zona bawaan properti uji. */
const hari = (geser: number) => new Date(Date.now() + (7 + 24 * geser) * 3_600_000).toISOString().slice(0, 10);
const buku = (page: Page) => page.getByRole('region', { name: /^Tagihan / });
const tagihan = (page: Page) => buku(page).getByRole('list', { name: 'Daftar tagihan' }).getByRole('listitem');

/** Gambar sungguhan, supaya pengecilan fotonya ikut diuji. */
async function foto(page: Page) {
  const isi = await page.evaluate(() => {
    const k = document.createElement('canvas');
    k.width = 2400;
    k.height = 3200;
    const c = k.getContext('2d');
    if (!c) throw new Error('kanvas 2D tidak tersedia');
    c.fillStyle = '#2f4cc0';
    c.fillRect(200, 200, 2000, 2800);
    return k.toDataURL('image/png').split(',')[1] ?? '';
  });
  return { name: 'bukti.png', mimeType: 'image/png', buffer: Buffer.from(isi, 'base64') };
}

test('tunggakan dibayar sebagian, dikoreksi, lalu lunas dengan kuitansi', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  // Sewa Rp1.500.000 dan denda tujuh hari.
  await expect(buku(page)).toContainText('Tunggakan Rp1.570.000');
  await expect(tagihan(page)).toHaveCount(2);
  await expect(tagihan(page).nth(1)).toContainText('Denda Rp70.000');
  expect(await tidakMelebar(page)).toBe(true);

  await page.getByRole('button', { name: 'Catat pembayaran' }).click();
  await expect(page.getByLabel('Jumlah (rupiah)')).toHaveValue('1.570.000');
  await page.getByLabel('Jumlah (rupiah)').fill('0');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByLabel('Jumlah (rupiah)')).toHaveAccessibleDescription('Isi jumlah yang dibayar.');
  await page.getByLabel('Jumlah (rupiah)').fill('500.000');
  await page.getByRole('button', { name: 'Simpan' }).dblclick();
  await expect(buku(page)).toContainText('Tunggakan Rp1.070.000');
  await expect(page.getByText(/^Kuitansi KW-/)).toHaveCount(1);

  const alamat = await page.getByRole('link', { name: 'Buka kuitansi' }).getAttribute('href');
  const kuitansi = await page.request.get(alamat ?? '');
  expect(kuitansi.headers()['content-type']).toBe('application/pdf');
  expect((await kuitansi.body()).toString('latin1')).toContain('Rp500.000');

  // Pembayaran yang sah tidak diedit, tetapi dibatalkan dengan alasan.
  await page.getByRole('button', { name: 'Batalkan', exact: true }).click();
  await page.getByRole('button', { name: 'Batalkan pembayaran' }).click();
  await expect(page.getByLabel('Alasan')).toHaveAttribute('aria-invalid', 'true');
  await page.getByLabel('Alasan').fill('Salah catat');
  await page.getByRole('button', { name: 'Batalkan pembayaran' }).click();
  await expect(buku(page)).toContainText('Dibatalkan Bu Rini: Salah catat');
  await expect(buku(page)).toContainText('Tunggakan Rp1.570.000');

  await page.getByRole('button', { name: 'Hapus denda' }).click();
  await expect(buku(page)).toContainText('Tunggakan Rp1.500.000');
  await page.getByRole('link', { name: 'Kamar 101, Melati' }).click();
  await page.getByRole('link', { name: 'Lihat di bangunan 3D' }).click();
  await page.getByRole('link', { name: 'Semua lantai' }).click();
  const arti = page.getByRole('list', { name: 'Arti warna' }).getByRole('listitem');
  await expect(arti).toHaveText(['Menunggak', 'Kosong']);

  await menu(page, 'Tagihan').click();
  await page
    .getByRole('region', { name: 'Menunggak' })
    .getByRole('link', { name: /Sari Dewi/ })
    .click();
  await page.getByRole('button', { name: 'Catat pembayaran' }).click();
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(tagihan(page).nth(1)).toContainText('Lunas');
  await menu(page, 'Tagihan').click();
  await expect(page.getByRole('region', { name: 'Lunas' })).toContainText('Sari Dewi');
  expect(await tidakMelebar(page)).toBe(true);
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(arti).toHaveText(['Lunas', 'Kosong']);
});

test('setoran penjaga dan bukti transfer penghuni menunggu pengesahan owner', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Pengaturan' }).click();
  await page.getByLabel('Cara bayar').fill('Bank Uji 000\na.n. Bu Rini');
  await page.getByLabel('Tenggang sebelum denda (hari)').fill('99');
  await page.getByRole('button', { name: 'Simpan aturan tagihan' }).click();
  await expect(page.getByLabel('Tenggang sebelum denda (hari)')).toHaveAttribute('aria-invalid', 'true');
  await page.getByLabel('Tenggang sebelum denda (hari)').fill('30');
  await page.getByRole('button', { name: 'Simpan aturan tagihan' }).click();
  await expect(page.getByText('Tersimpan')).toBeVisible();

  await menu(page, 'Undangan').click();
  await page.getByRole('checkbox', { name: 'Melati' }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  const penjaga = await bergabung(browser, await tautan(page), 'Pak Joko');
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');

  await menu(penjaga, 'Tagihan').click();
  await penjaga
    .getByRole('region', { name: 'Menunggak' })
    .getByRole('link', { name: /Sari Dewi/ })
    .click();
  await expect(buku(penjaga)).toContainText('Menunggak');
  await expect(buku(penjaga).getByText(/Rp/)).toHaveCount(0);
  await penjaga.getByRole('button', { name: 'Catat setoran tunai' }).click();
  await penjaga.getByLabel('Jumlah (rupiah)').fill('500.000');
  await penjaga.getByRole('button', { name: 'Kirim' }).click();
  await expect(buku(penjaga)).toContainText('Menunggu pengesahan');
  await expect(penjaga.getByRole('button', { name: 'Sahkan' })).toHaveCount(0);
  expect(await tidakMelebar(penjaga)).toBe(true);

  await menu(penghuni, 'Tagihan').click();
  await expect(buku(penghuni)).toContainText('Bank Uji 000');
  await expect(buku(penghuni)).toContainText('Tunggakan Rp1.500.000');
  await penghuni.getByRole('button', { name: 'Kirim bukti transfer' }).click();
  await penghuni.getByLabel('Jumlah (rupiah)').fill('1.000.000');
  await penghuni.getByRole('button', { name: 'Kirim', exact: true }).click();
  await expect(penghuni.getByLabel('Bukti transfer', { exact: true })).toHaveAccessibleDescription(
    'Lampirkan bukti transfernya.',
  );
  await penghuni.getByLabel('Bukti transfer', { exact: true }).setInputFiles(await foto(penghuni));
  await penghuni.getByRole('button', { name: 'Kirim', exact: true }).click();
  await expect(penghuni.getByRole('link', { name: 'Lihat bukti' })).toBeVisible();
  await expect(buku(penghuni)).toContainText('Tunggakan Rp1.500.000');
  expect(await tidakMelebar(penghuni)).toBe(true);

  await menu(page, 'Tagihan').click();
  const antrean = page.getByRole('region', { name: 'Menunggu pengesahan' });
  await expect(antrean.getByRole('listitem')).toHaveCount(2);
  const bukti = await page.request.get(
    (await antrean.getByRole('link', { name: 'Lihat bukti' }).getAttribute('href')) ?? '',
  );
  expect(bukti.headers()['content-type']).toBe('image/jpeg');
  // Foto besar dikecilkan sebelum dikirim.
  expect((await bukti.body()).length).toBeLessThan(500_000);
  await antrean.getByRole('listitem').filter({ hasText: 'Transfer' }).getByRole('button', { name: 'Sahkan' }).click();
  await expect(antrean.getByRole('listitem')).toHaveCount(1);
  await antrean.getByRole('button', { name: 'Sahkan' }).click();
  await expect(antrean).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Lunas' })).toContainText('Sari Dewi');

  await penghuni.reload();
  await expect(tagihan(penghuni).nth(1)).toContainText('Lunas');
  await expect(penghuni.getByRole('link', { name: 'Buka kuitansi' })).toHaveCount(2);
});
