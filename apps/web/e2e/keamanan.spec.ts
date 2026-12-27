import { expect, type Page, test } from '@playwright/test';
import {
  bergabung,
  daftar,
  hari,
  kodeAutentikator,
  masukkan,
  menu,
  nyalakanDuaLangkah,
  SANDI,
  tambahProperti,
  tautan,
  tidakMelebar,
} from './bantu';

const akun = (page: Page) => page.getByRole('banner').getByRole('link', { name: /Bu Rini|Sari/ });

async function isiMasuk(page: Page, email: string, sandi = SANDI) {
  await page.getByLabel('Email atau nomor HP').fill(email);
  await page.getByLabel('Kata sandi', { exact: true }).fill(sandi);
  await page.getByRole('button', { name: 'Masuk' }).click();
}

test('masuk dengan kode autentikator, lalu dengan kode cadangan', async ({ page }) => {
  const email = await daftar(page);
  await akun(page).click();
  const { kunci, kode } = await nyalakanDuaLangkah(page);
  expect(await tidakMelebar(page)).toBe(true);
  const keluar = async () => {
    await page.getByRole('button', { name: 'Keluar', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Masuk', exact: true })).toBeVisible();
  };

  await keluar();
  await isiMasuk(page, email);
  const isian = page.getByLabel('Kode verifikasi');
  await expect(isian).toBeFocused();
  await expect(page.getByText('Isi kode dari aplikasi autentikator Anda.')).toHaveCount(0);
  await isian.fill('000000');
  await page.getByRole('button', { name: 'Masuk' }).click();
  await expect(isian).toHaveAccessibleDescription(/Kode salah/);
  // Kode sekarang sudah terpakai saat menyalakannya, jadi dipakai yang berikutnya.
  await isian.fill(kodeAutentikator(kunci, 1));
  await page.getByRole('button', { name: 'Masuk' }).click();
  await expect(akun(page)).toBeVisible();

  await page.goto('/akun');
  await keluar();
  await isiMasuk(page, email);
  await page.getByRole('button', { name: 'Pakai kode cadangan' }).click();
  await page.getByLabel('Kode cadangan').fill(kode[0] ?? '');
  await page.getByRole('button', { name: 'Masuk' }).click();
  await expect(akun(page)).toBeVisible();
  await page.goto('/akun');
  await expect(page.getByText('Tersisa 9 kode cadangan')).toBeVisible();
});

test('data akun dan kata sandi diganti sendiri', async ({ page }) => {
  await daftar(page);
  await akun(page).click();
  await page.getByRole('button', { name: 'Ubah data akun' }).click();
  const baru = `baru${Date.now()}@uji.test`;
  await page.getByRole('textbox', { name: 'Email' }).fill(baru);
  await page.getByLabel('Kata sandi sekarang', { exact: true }).fill('kata-sandi-salah');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByLabel('Kata sandi sekarang', { exact: true })).toHaveAccessibleDescription(
    'Kata sandi salah.',
  );
  await page.getByLabel('Kata sandi sekarang', { exact: true }).fill(SANDI);
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByText('Data akun tersimpan.')).toBeVisible();
  await expect(page.getByText(baru).first()).toBeVisible();

  await page.getByRole('button', { name: 'Ganti kata sandi' }).click();
  await page.getByLabel('Kata sandi sekarang', { exact: true }).fill(SANDI);
  await page.getByLabel('Kata sandi baru', { exact: true }).fill('sandi-yang-baru');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByText('Kata sandi sudah diganti.')).toBeVisible();
  await page.getByRole('button', { name: 'Keluar', exact: true }).click();
  await isiMasuk(page, baru, 'sandi-yang-baru');
  await expect(akun(page)).toBeVisible();
});

test('penghuni menghapus akun, lalu owner menghapus datanya', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await masukkan(page, '101', 'Sari Dewi', hari(1));
  const alamat = page.url();
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');

  await akun(penghuni).click();
  const unduh = penghuni.waitForEvent('download');
  await penghuni.getByRole('link', { name: 'Unduh data saya' }).click();
  expect((await unduh).suggestedFilename()).toMatch(/^data-saya-.*\.json$/);
  await penghuni.getByRole('button', { name: 'Hapus akun' }).click();
  await penghuni.getByLabel('Kata sandi sekarang', { exact: true }).fill(SANDI);
  await penghuni.getByRole('button', { name: 'Hapus akun selamanya' }).click();
  await expect(penghuni).toHaveURL('/');
  await penghuni.goto(alamat);
  await expect(penghuni.getByRole('heading', { name: 'Masuk', exact: true })).toBeVisible();

  await page.goto(alamat);
  await expect(page.getByText(/meminta data pribadinya di sini ikut dihapus/)).toBeVisible();
  // Tombol yang sama juga ada di setiap tagihan, jadi yang dipakai adalah milik kontraknya.
  await page.getByRole('button', { name: 'Batalkan', exact: true }).first().click();
  const batal = page.getByRole('form', { name: /^Batalkan kontrak/ });
  await batal.getByLabel('Alasan').fill('Tidak jadi');
  await batal.getByRole('button', { name: 'Batalkan kontrak' }).click();
  await page.getByRole('button', { name: 'Hapus data pribadi' }).click();
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('dialog').getByRole('button', { name: 'Hapus data pribadi' }).click();
  await expect(page.getByRole('heading', { name: 'Penghuni dihapus' })).toBeVisible();
  await expect(page.getByText('Sari Dewi')).toHaveCount(0);
});

test('owner menutup kos dan membatalkannya', async ({ page }) => {
  await daftar(page);
  await menu(page, 'Langganan').click();
  await page.getByRole('button', { name: 'Tutup kos' }).click();
  await page.getByLabel('Kata sandi Anda', { exact: true }).fill(SANDI);
  await page.getByRole('button', { name: 'Jadwalkan penghapusan' }).click();
  await expect(page.getByText(/^Kos ini ditutup, dan semua datanya dihapus pada/)).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);
  await page.getByRole('button', { name: 'Batalkan penutupan' }).click();
  await expect(page.getByText(/^Kos ini ditutup/)).toBeHidden();
  await menu(page, 'Riwayat').click();
  await expect(page.getByText('Bu Rini membatalkan penutupan kos')).toBeVisible();
});
