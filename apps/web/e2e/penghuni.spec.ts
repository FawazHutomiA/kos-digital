import { type Browser, expect, type Page, test } from '@playwright/test';
import { angka, daftar, orangLain, SANDI, tambahProperti, tidakMelebar } from './bantu';

const menu = (page: Page, name: string) =>
  page.getByRole('navigation', { name: 'Kos', exact: true }).getByRole('link', { name });
const tautan = (page: Page) => page.getByLabel('Tautan', { exact: true }).inputValue();

async function bergabung(browser: Browser, alamat: string, nama: string) {
  const page = await orangLain(browser, alamat);
  await page.getByLabel('Nama Anda').fill(nama);
  await page.getByLabel('Nomor HP').fill(`0812${angka()}`);
  await page.getByLabel('Buat kata sandi').fill(SANDI);
  await page.getByRole('button', { name: 'Buat akun dan bergabung' }).click();
  await expect(page.getByRole('heading', { name: 'Kos Rini' })).toBeVisible();
  return page;
}

async function masukkan(page: Page, kamar: string, nama: string, jaminan = '500.000') {
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await page.getByRole('link', { name: new RegExp(`^${kamar}`) }).click();
  await page.getByRole('link', { name: 'Masukkan penghuni' }).click();
  await page.getByLabel('Nama penghuni').fill(nama);
  await page.getByLabel('Nomor HP penghuni').fill('0812 3456 7890');
  await page.getByLabel(/^Uang jaminan/).fill(jaminan);
  await page.getByRole('checkbox', { name: /setuju/ }).check();
  await page.getByRole('button', { name: 'Simpan penghuni' }).click();
  await expect(page.getByRole('heading', { name: nama, exact: true })).toBeVisible();
}

/** Bagian gambar yang birunya kuat, seperti garis depan kamar terisi. Garis kamar kosong abu-abu. */
async function bagianBiru(page: Page) {
  const kanvas = page.locator('canvas').filter({ visible: true });
  const png = (await kanvas.screenshot()).toString('base64');
  return page.evaluate(async (isi) => {
    const gambar = await createImageBitmap(await (await fetch(`data:image/png;base64,${isi}`)).blob());
    const papan = new OffscreenCanvas(gambar.width, gambar.height).getContext('2d');
    if (!papan) throw new Error('kanvas 2D tidak tersedia');
    papan.drawImage(gambar, 0, 0);
    const { data } = papan.getImageData(0, 0, gambar.width, gambar.height);
    let biru = 0;
    for (let i = 0; i < data.length; i += 4) if ((data[i + 2] ?? 0) - (data[i] ?? 0) > 110) biru++;
    return biru / (data.length / 4);
  }, png);
}

test('penghuni masuk, terlihat di 3D, pindah, lalu keluar dengan hitungan jaminan', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  const label = page.locator('[aria-hidden=true]').getByText('102', { exact: true }).filter({ visible: true });
  await expect(label).toBeVisible();
  const arti = page.getByRole('list', { name: 'Arti warna' });
  await expect(arti.getByRole('listitem')).toHaveText(['Kosong']);
  const sebelum = await bagianBiru(page);

  await masukkan(page, '101', 'Sari Dewi');
  expect(await tidakMelebar(page)).toBe(true);
  const kontrak = page.getByRole('region', { name: 'Kontrak', exact: true });
  await expect(kontrak).toContainText('Rp1.500.000 per bulan');
  await expect(kontrak).toContainText('Tanpa batas waktu');
  await page.getByRole('link', { name: 'Kamar 101, Melati' }).click();
  await page.getByRole('link', { name: 'Semua kamar Melati' }).click();
  await expect(page.getByRole('link', { name: /^101/ })).toContainText('TerisiSari Dewi');
  await expect(page.getByRole('link', { name: /^102/ })).toContainText('Kosong');

  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(arti.getByRole('listitem')).toHaveText(['Kosong', 'Terisi']);
  await expect(label).toBeVisible();
  expect(await bagianBiru(page)).toBeGreaterThan(sebelum + 0.001);
  const kamar = page.getByRole('region', { name: 'Daftar kamar' });
  await kamar.getByRole('link', { name: /^101/ }).click();
  // Kamar yang terisi tidak perlu simulasi penawaran.
  await expect(page.getByRole('heading', { name: 'Kamar 101' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Simulasi' })).toHaveCount(0);
  await page.getByRole('link', { name: 'Sari Dewi' }).click();

  await page.getByRole('button', { name: 'Pindah kamar' }).click();
  await expect(page.getByLabel('Kamar baru').getByRole('option')).toHaveText(['102, lantai 1']);
  await page.getByLabel(/^Harga per bulan/).fill('1.600.000');
  await page.getByRole('button', { name: 'Pindahkan' }).click();
  await expect(page.getByRole('link', { name: 'Kamar 102, Melati' })).toBeVisible();
  await expect(kontrak).toContainText('Rp1.600.000 per bulan');

  await page.getByRole('button', { name: 'Rencana keluar' }).click();
  await page.getByLabel('Tanggal keluar').fill('2020-01-01');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByLabel('Tanggal keluar')).toHaveAccessibleDescription(/^Isi tanggal/);
  await page.getByRole('button', { name: 'Batal', exact: true }).click();

  await page.getByRole('button', { name: 'Proses keluar' }).click();
  await page.getByRole('combobox', { name: 'Lemari' }).selectOption('Rusak');
  await page.getByLabel('Biaya lemari').fill('200.000');
  await page.getByRole('button', { name: 'Tambah potongan' }).click();
  await page.getByLabel('Keterangan').fill('Sewa terakhir');
  await page.getByLabel('Jumlah (rupiah)').fill('400.000');
  const formulir = page.getByRole('form', { name: 'Proses keluar Sari Dewi' });
  await expect(formulir).toContainText('Masih harus dibayar penghuniRp100.000');
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('button', { name: 'Selesaikan kontrak' }).click();
  const hasil = page.getByRole('region', { name: 'Hasil pemeriksaan keluar' });
  await expect(hasil).toContainText('Lemari, rusakRp200.000');
  await expect(hasil).toContainText('Masih harus dibayar penghuniRp100.000');

  // Riwayatnya tetap ada, dan kamarnya kosong lagi.
  await menu(page, 'Penghuni').click();
  await expect(page.getByRole('region', { name: 'Pernah tinggal' })).toContainText('Sari Dewi');
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await expect(page.getByRole('link', { name: /^102/ })).toContainText('Kosong');
});

test('penjaga mengusulkan penghuni di bawah 18 tahun, lalu owner menyetujui', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await menu(page, 'Undangan').click();
  await page.getByRole('checkbox', { name: 'Melati' }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  const penjaga = await bergabung(browser, await tautan(page), 'Pak Joko');

  await penjaga.getByRole('link', { name: /^Melati/ }).click();
  await penjaga.getByRole('link', { name: /^101/ }).click();
  await penjaga.getByRole('link', { name: 'Usulkan penghuni' }).click();
  await expect(penjaga.getByText(/Rp|rupiah/)).toHaveCount(0);
  await penjaga.getByLabel('Nama penghuni').fill('Budi');
  await penjaga.getByLabel('Nomor HP penghuni').fill('081234567890');
  await penjaga.getByRole('checkbox', { name: /di bawah 18 tahun$/ }).check();
  await penjaga.getByLabel('Nama orang tua atau wali').fill('Bu Ani');
  const kirim = penjaga.getByRole('button', { name: 'Kirim usulan' });
  await kirim.click();
  await expect(penjaga.getByLabel('Nomor HP orang tua atau wali')).toHaveAccessibleDescription(/nomor HP yang benar/);
  await penjaga.getByLabel('Nomor HP orang tua atau wali').fill('081298765432');
  await kirim.click();
  await expect(penjaga.getByRole('alert').filter({ hasText: 'setelah penghuni atau walinya setuju' })).toBeVisible();
  await penjaga.getByRole('checkbox', { name: /setuju/ }).check();
  await kirim.click();
  await expect(penjaga.getByText('Menunggu persetujuan')).toBeVisible();
  await expect(penjaga.getByRole('button', { name: 'Setujui' })).toHaveCount(0);
  await expect(penjaga.getByRole('button', { name: 'Tarik usulan' })).toBeVisible();
  expect(await tidakMelebar(penjaga)).toBe(true);

  await menu(page, 'Penghuni').click();
  await page.getByRole('region', { name: 'Menunggu persetujuan' }).getByRole('link', { name: /Budi/ }).click();
  await expect(page.getByRole('region', { name: 'Data penghuni' })).toContainText('Bu Ani, +6281298765432');
  await page.getByRole('button', { name: 'Setujui' }).click();
  await expect(page.getByLabel('Harga per bulan')).toHaveValue('1.500.000');
  await page.getByLabel('Uang jaminan').fill('750.000');
  await page.getByRole('button', { name: 'Setujui' }).click();
  await expect(page.getByText('Tinggal', { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Kontrak', exact: true })).toContainText('Rp750.000');
});

test('penghuni hanya melihat kontrak dan kamarnya sendiri', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await masukkan(page, '102', 'Orang Lain');
  await masukkan(page, '101', 'Sari Dewi');
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');

  await expect(menu(penghuni, 'Penghuni')).toHaveCount(0);
  await penghuni.getByRole('link', { name: /Sari Dewi/ }).click();
  await expect(penghuni.getByRole('region', { name: 'Kontrak', exact: true })).toContainText('Rp500.000');
  await expect(penghuni.getByRole('region', { name: 'Tindakan' })).toHaveCount(0);
  await penghuni.getByRole('link', { name: 'Kamar saya' }).first().click();
  await penghuni.getByRole('link', { name: 'Lihat kamar 101 di bangunan 3D' }).click();
  await expect(penghuni.getByRole('heading', { name: 'Kamar 101' })).toBeVisible();
  await penghuni.getByRole('link', { name: 'Semua lantai' }).click();
  const daftarKamar = penghuni.getByRole('region', { name: 'Daftar kamar' });
  await expect(daftarKamar.getByRole('link')).toHaveCount(1);
  await expect(penghuni.getByText(/102|Orang Lain/)).toHaveCount(0);
  await penghuni.getByRole('button', { name: 'Tampilkan denah 2D' }).click();
  await expect(penghuni.locator('[aria-hidden=true]').getByText('101', { exact: true })).toBeVisible();
  expect(await tidakMelebar(penghuni)).toBe(true);

  await page.reload();
  await expect(page.getByRole('region', { name: 'Data penghuni' })).toContainText('Sudah tersambung');
  await expect(page.getByRole('button', { name: 'Undang ke aplikasi' })).toHaveCount(0);
});
