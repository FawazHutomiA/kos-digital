import { expect, test } from '@playwright/test';
import { angka, daftar, orangLain, SANDI, tambahProperti, tidakMelebar } from './bantu';

test('owner memasukkan kos tiga lantai lewat panduan awal', async ({ page }) => {
  await daftar(page);
  await page.getByRole('link', { name: 'Tambah properti' }).click();
  await page.getByLabel('Nama properti').fill('Kos Melati');
  await page.getByLabel('Jumlah lantai').fill('3');
  await page.getByLabel('Kamar per lantai').fill('4');
  await expect(page.getByText('Akan dibuat 12 kamar, bernomor 101 sampai 304.')).toBeVisible();
  await page.getByLabel('Harga sewa per bulan').fill('1.500.000');
  expect(await tidakMelebar(page)).toBe(true);

  // Isian yang salah ditunjuk dan langsung dituju, meskipun tadinya di luar layar.
  await page.getByLabel('Lebar (meter)').fill('9');
  await page.getByRole('button', { name: 'Buat properti' }).click();
  await expect(page.getByLabel('Lebar (meter)')).toHaveAccessibleDescription('Isi lebar 2,4 sampai 6 meter.');
  await expect(page.getByLabel('Lebar (meter)')).toBeFocused();
  await page.getByLabel('Lebar (meter)').fill('3,5');
  await page.getByRole('button', { name: 'Buat properti' }).click();

  await expect(page.getByRole('heading', { name: 'Kos Melati' })).toBeVisible();
  for (const lantai of [1, 2, 3]) {
    const bagian = page.getByRole('region', { name: `Lantai ${lantai}` });
    await expect(bagian.getByRole('link')).toHaveCount(4);
  }
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('navigation', { name: 'Kos', exact: true }).getByRole('link', { name: 'Properti' }).click();
  await expect(page.getByRole('link', { name: /Kos Melati/ })).toContainText('3 lantai · 12 kamar');

  // Panduan untuk properti berikutnya mulai dari kosong.
  await page.getByRole('link', { name: 'Tambah properti' }).click();
  await expect(page.getByLabel('Nama properti')).toHaveValue('');
});

test('nomor ganda ditolak, dan kamar bisa diarsipkan lalu dipulihkan', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await page.getByRole('button', { name: 'Tambah kamar' }).click();
  await page.getByLabel('Nomor kamar').fill('102, 103');
  await page.getByRole('button', { name: 'Tambah', exact: true }).click();
  await expect(page.getByLabel('Nomor kamar')).toHaveAccessibleDescription('Nomor 102 sudah dipakai kamar lain.');
  await page.getByLabel('Nomor kamar').fill('103, A-1');
  await page.getByRole('button', { name: 'Tambah', exact: true }).click();
  await expect(page.getByRole('link', { name: /^A-1/ })).toBeVisible();

  await page.getByRole('link', { name: /^102/ }).click();
  await page.getByRole('button', { name: 'Arsipkan kamar' }).click();
  await expect(page.getByText('Kamar ini diarsipkan.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ubah kamar' })).toBeHidden();
  await page.getByRole('link', { name: 'Semua kamar Melati' }).click();
  await expect(page.getByRole('region', { name: 'Lantai 1' }).getByRole('link')).toHaveCount(3);
  await page.getByText('Arsip (1 kamar)').click();
  await page.getByRole('link', { name: /^102/ }).click();
  await page.getByRole('button', { name: 'Pulihkan kamar' }).click();
  await expect(page.getByRole('button', { name: 'Ubah kamar' })).toBeVisible();
});

test('mengganti tipe kamar tidak menghilangkan riwayat barang', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Tipe kamar' }).click();
  await page.getByRole('button', { name: 'Tambah tipe kamar' }).click();
  await page.getByLabel('Nama tipe').fill('Ber-AC');
  await page.getByRole('textbox', { name: /Harga sewa/ }).fill('2.000.000');
  await page.getByRole('checkbox', { name: 'AC' }).check();
  await page.getByRole('checkbox', { name: 'Lemari' }).uncheck();
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByRole('listitem', { name: 'Ber-AC' })).toContainText('Belum dipakai kamar aktif');

  await page.getByRole('link', { name: 'Kamar', exact: true }).click();
  await page.getByRole('link', { name: /^101/ }).click();
  const lemari = page.getByRole('region', { name: 'Barang', exact: true }).getByRole('listitem', { name: 'Lemari' });
  await lemari.getByRole('button', { name: 'Isi tanggal' }).click();
  await lemari.getByLabel('Tanggal dipasang').fill('2024-05-01');
  await lemari.getByRole('button', { name: 'Simpan' }).click();
  await expect(lemari).toContainText('Dipasang 1 Mei 2024');
  const kasur = page.getByRole('listitem', { name: 'Kasur' });
  await kasur.getByRole('button', { name: 'Ganti baru' }).click();
  await kasur.getByLabel('Tanggal diganti').fill('2025-02-03');
  await kasur.getByRole('button', { name: 'Simpan' }).click();
  await expect(kasur).toContainText('Dipasang 3 Februari 2025');

  await page.getByRole('button', { name: 'Ubah kamar' }).click();
  await page.getByLabel('Tipe kamar').selectOption('Ber-AC');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByText('Rp2.000.000 per bulan')).toBeVisible();
  const riwayat = page.getByRole('region', { name: 'Riwayat barang' });
  await expect(riwayat).toContainText('Dipasang 1 Mei 2024, dilepas');
  await expect(riwayat.getByRole('listitem')).toHaveCount(2);
  await expect(lemari).toBeHidden();
  expect(await tidakMelebar(page)).toBe(true);
});

test('penjaga melihat kamar di properti tugasnya, tetapi tidak bisa mengubahnya', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  const properti = page.url();
  await page.getByRole('link', { name: 'Undangan' }).click();
  await page.getByRole('radio', { name: /Penjaga/ }).check();
  await page.getByRole('checkbox', { name: 'Melati' }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  const penjaga = await orangLain(browser, await page.getByLabel('Tautan', { exact: true }).inputValue());
  await penjaga.getByLabel('Nama Anda').fill('Pak Joko');
  await penjaga.getByLabel('Nomor HP').fill(`0812${angka()}`);
  await penjaga.getByLabel('Buat kata sandi').fill(SANDI);
  await penjaga.getByRole('button', { name: 'Buat akun dan bergabung' }).click();

  await penjaga.getByRole('link', { name: /Melati/ }).click();
  await expect(penjaga.getByRole('link', { name: /^101/ })).toBeVisible();
  await expect(penjaga.getByText('Rp1.500.000')).toBeHidden();
  await expect(penjaga.getByRole('link', { name: 'Pengaturan' })).toBeHidden();
  await expect(penjaga.getByRole('button', { name: 'Tambah kamar' })).toBeHidden();
  await penjaga.getByRole('link', { name: /^101/ }).click();
  await expect(penjaga.getByRole('listitem', { name: 'Kasur' })).toBeVisible();
  await expect(penjaga.getByRole('button', { name: /Ubah|Arsipkan|Ganti|Isi/ })).toHaveCount(0);

  await penjaga.goto(`${properti}/bangunan`);
  await penjaga.getByRole('link', { name: /^101/ }).click();
  await expect(penjaga.getByRole('heading', { name: 'Kamar 101' })).toBeVisible();
  await expect(penjaga.getByRole('region', { name: 'Simulasi' })).toHaveCount(0);
  await expect(penjaga.getByText(/Rp/)).toHaveCount(0);

  await penjaga.goto(`${properti}/pengaturan`);
  await expect(penjaga.getByText('Halaman tidak ditemukan')).toBeVisible();
});
