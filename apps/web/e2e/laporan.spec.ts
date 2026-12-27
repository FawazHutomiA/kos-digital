import { readFileSync } from 'node:fs';
import { expect, type Page, test } from '@playwright/test';
import { daftar, hari, menu, tambahProperti, tidakMelebar } from './bantu';

const pilih = (page: Page, name: string, isi: string) =>
  page
    .getByLabel('File CSV atau Excel (.xlsx)')
    .setInputFiles({ name, mimeType: 'text/csv', buffer: Buffer.from(isi) });

const hasil = (page: Page) => page.getByRole('region', { name: 'Hasil pemeriksaan' });

test('file yang salah disebut barisnya, lalu yang benar disimpan dan masuk laporan', async ({ page }) => {
  await daftar(page);
  await menu(page, 'Laporan').click();
  await expect(page.getByText('Belum ada yang bisa dilaporkan')).toBeVisible();
  // Menu yang panjang bergeser ke samping, bukan bertumpuk.
  const bertumpuk = await page
    .getByRole('navigation', { name: 'Kos', exact: true })
    .getByRole('link')
    .evaluateAll((semua) => semua.filter((a) => a.scrollWidth > a.clientWidth).map((a) => a.textContent));
  expect(bertumpuk).toEqual([]);

  // Pelanggan pindahan mulai dari properti tanpa kamar.
  await tambahProperti(page, 'Melati', 1, 0);
  await expect(page.getByText('Belum ada kamar')).toBeVisible();
  await page.getByRole('link', { name: 'Impor dari file' }).click();
  const contoh = await page.getByRole('link', { name: 'Unduh contoh file' }).getAttribute('href');
  const judul = (await (await page.request.get(contoh ?? '')).text()).split(/\r?\n/)[0] ?? '';
  expect(judul).toContain('Nomor kamar;Lantai');

  const kepala = 'Nomor kamar;Lantai;Nama penghuni;Nomor HP;Mulai tinggal;Catatan';
  await pilih(page, 'kos.csv', `${kepala}\n101;1;Sari Dewi;081234567890;${hari(-10)};x\n102;4;;;;\n`);
  await page.getByRole('button', { name: 'Periksa file' }).click();
  await expect(hasil(page).getByRole('heading')).toHaveText('1 dari 2 baris perlu diperbaiki');
  await expect(hasil(page).getByRole('listitem').first()).toContainText('Baris 3, kamar 102');
  await expect(hasil(page)).toContainText('tidak ikut disimpan: Catatan');
  await expect(page.getByRole('button', { name: 'Simpan semuanya' })).toHaveCount(0);
  expect(await tidakMelebar(page)).toBe(true);

  await pilih(page, 'kos.csv', `${kepala}\n101;1;Sari Dewi;081234567890;${hari(-10)};\n102;1;;;;\n`);
  await expect(hasil(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Periksa file' }).click();
  await expect(hasil(page)).toContainText('2 kamar baru dan 1 penghuni');
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('button', { name: 'Simpan semuanya' }).click();
  await expect(page.getByText('Data hanya boleh disimpan setelah')).toBeVisible();
  await page.getByRole('checkbox', { name: /setuju/ }).check();
  await page.getByRole('button', { name: 'Simpan semuanya' }).click();
  await expect(page.getByRole('heading', { name: 'Data sudah disimpan' })).toBeFocused();
  await page.getByRole('link', { name: 'Lihat kamar' }).click();
  await page.getByRole('link', { name: /^101/ }).click();
  await expect(page.getByRole('heading', { name: 'Kamar 101' })).toBeVisible();
  await page.getByRole('link', { name: /Sari Dewi/ }).click();

  // Penghuni dari impor langsung punya tagihan, dan pembayarannya terhitung di laporan.
  await page.getByRole('button', { name: 'Catat pembayaran' }).click();
  await page.getByLabel('Jumlah (rupiah)').fill('400.000');
  const ukur = page.waitForRequest((r) => r.url().endsWith('/pemakaian') && r.method() === 'POST');
  await page.getByRole('button', { name: 'Simpan' }).click();
  expect((await ukur).postDataJSON()).toMatchObject({ fitur: 'catat_pembayaran', detik: expect.any(Number) });

  await menu(page, 'Laporan').click();
  await expect(page.getByText('Tunai Rp400.000')).toBeVisible();
  await expect(page.getByText('1 dari 2 kamar')).toBeVisible();
  // Sewa Rp1.500.000 dan denda Rp70.000, dikurangi yang sudah dibayar.
  await expect(page.getByRole('region', { name: 'Tunggakan hari ini' })).toContainText('Rp1.170.000');
  expect(await tidakMelebar(page)).toBe(true);

  const unduhan = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Uang masuk dan keluar' }).click();
  const berkas = await unduhan;
  expect(berkas.suggestedFilename()).toMatch(/^transaksi-\d{4}-\d{2}\.csv$/);
  const csv = readFileSync(await berkas.path(), 'utf8');
  expect(csv).toContain(';Melati;101;Pembayaran tunai;Sari Dewi;');
  expect(csv).toContain(';400000;');

  await page.getByRole('button', { name: 'Bulan sebelumnya' }).click();
  await expect(page.getByText('Tunai Rp400.000')).toHaveCount(0);
  await page.getByRole('button', { name: 'Bulan berikutnya' }).click();
  await expect(page.getByText('Tunai Rp400.000')).toBeVisible();
  await menu(page, 'Riwayat').click();
  await expect(page.getByText(/mengimpor 2 kamar dan 1 penghuni ke Melati/)).toBeVisible();
});

test('berkas yang bukan tabel ditolak dengan jelas', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Impor dari file' }).click();
  const isian = page.getByLabel('File CSV atau Excel (.xlsx)');
  await page.getByRole('button', { name: 'Periksa file' }).click();
  await expect(isian).toHaveAccessibleDescription(/kosong/);
  await pilih(page, 'nota.pdf', '%PDF-1.7');
  await page.getByRole('button', { name: 'Periksa file' }).click();
  await expect(isian).toHaveAccessibleDescription(/tidak bisa dibaca/);
});
