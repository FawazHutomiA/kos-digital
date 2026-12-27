import { createHmac } from 'node:crypto';
import { type Browser, expect, type Page } from '@playwright/test';

export const SANDI = 'rahasia-untuk-uji';
export const angka = () => String(Math.floor(Math.random() * 1e9)).padStart(9, '0');

export const tidakMelebar = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth);

export async function daftar(page: Page) {
  const email = `owner${angka()}@uji.test`;
  await page.goto('/daftar');
  await page.getByLabel('Nama Anda').fill('Bu Rini');
  await page.getByLabel('Nama usaha kos').fill('Kos Rini');
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Kata sandi', { exact: true }).fill(SANDI);
  await page.getByRole('button', { name: 'Buat akun' }).click();
  await expect(page.getByRole('heading', { name: 'Kos Rini' })).toBeVisible();
  return email;
}

export async function orangLain(browser: Browser, tautan: string) {
  const konteks = await browser.newContext();
  const page = await konteks.newPage();
  await page.goto(tautan);
  return page;
}

/** Isi panduan awal. Isian lain memakai nilai bawaannya. */
export async function tambahProperti(page: Page, nama: string, lantai = 1, kamar = 1, panjang = 3) {
  await page.getByRole('navigation', { name: 'Kos' }).getByRole('link', { name: 'Properti' }).click();
  await page.getByRole('link', { name: 'Tambah properti', exact: true }).click();
  await page.getByLabel('Nama properti').fill(nama);
  await page.getByLabel('Jumlah lantai').fill(String(lantai));
  await page.getByLabel('Kamar per lantai').fill(String(kamar));
  await page.getByLabel('Panjang (meter)').fill(String(panjang));
  await page.getByLabel('Harga sewa per bulan').fill('1.500.000');
  await page.getByRole('button', { name: 'Buat properti' }).click();
  await expect(page.getByRole('heading', { name: nama })).toBeVisible();
}

export const menu = (page: Page, name: string) =>
  page.getByRole('navigation', { name: 'Kos', exact: true }).getByRole('link', { name });

export const tautan = (page: Page) => page.getByLabel('Tautan', { exact: true }).inputValue();

export async function bergabung(browser: Browser, alamat: string, nama: string) {
  const page = await orangLain(browser, alamat);
  await page.getByLabel('Nama Anda').fill(nama);
  await page.getByLabel('Nomor HP').fill(`0812${angka()}`);
  await page.getByLabel('Buat kata sandi').fill(SANDI);
  await page.getByRole('button', { name: 'Buat akun dan bergabung' }).click();
  await expect(page.getByRole('heading', { name: 'Kos Rini' })).toBeVisible();
  return page;
}

/** Isian lain memakai nilai bawaannya, kecuali tanggal mulainya diisi. */
export async function masukkan(page: Page, kamar: string, nama: string, mulai?: string) {
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await page.getByRole('link', { name: new RegExp(`^${kamar}`) }).click();
  await page.getByRole('link', { name: 'Masukkan penghuni' }).click();
  await page.getByLabel('Nama penghuni').fill(nama);
  await page.getByLabel('Nomor HP penghuni').fill('0812 3456 7890');
  await page.getByLabel(/^Uang jaminan/).fill('500.000');
  if (mulai) await page.getByLabel('Mulai tinggal').fill(mulai);
  await page.getByRole('checkbox', { name: /setuju/ }).check();
  await page.getByRole('button', { name: 'Simpan penghuni' }).click();
  await expect(page.getByRole('heading', { name: nama, exact: true })).toBeVisible();
}

/** Tanggal di WIB, zona bawaan properti uji. */
export const hari = (geser: number) => new Date(Date.now() + (7 + 24 * geser) * 3_600_000).toISOString().slice(0, 10);

/** Gambar sungguhan, supaya pengecilan fotonya ikut diuji. */
export async function foto(page: Page) {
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

/** Kode autentikator seperti yang dibuat aplikasi di HP. `geser` memakai kode sesudahnya. */
export function kodeAutentikator(kunci: string, geser = 0) {
  const bit = [...kunci.replaceAll(' ', '')]
    .map((h) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(h).toString(2).padStart(5, '0'))
    .join('');
  const rahasia = Buffer.from((bit.match(/.{8}/g) ?? []).map((b) => Number.parseInt(b, 2)));
  const langkah = Buffer.alloc(8);
  langkah.writeBigInt64BE(BigInt(Math.floor(Date.now() / 30_000) + geser));
  const hash = createHmac('sha1', rahasia).update(langkah).digest();
  const angka = hash.readUInt32BE((hash.at(-1) ?? 0) & 15) & 0x7fffffff;
  return String(angka % 1_000_000).padStart(6, '0');
}

/** Dari halaman Akun. Hasilnya kunci autentikator dan kode cadangannya. */
export async function nyalakanDuaLangkah(page: Page) {
  await page.getByRole('button', { name: 'Nyalakan verifikasi' }).click();
  await page.getByLabel('Kata sandi sekarang', { exact: true }).fill(SANDI);
  await page.getByRole('button', { name: 'Lanjut' }).click();
  const kunci = (await page.getByTestId('kunci-autentikator').textContent()) ?? '';
  await page.getByLabel('Kode verifikasi').fill(kodeAutentikator(kunci));
  // Tombol pemberitahuan di halaman yang sama bernama sama.
  const hubungkan = page.getByRole('form', { name: 'Hubungkan aplikasi' });
  await hubungkan.getByRole('button', { name: 'Nyalakan' }).click();
  const cadangan = page.getByRole('region', { name: 'Kode cadangan' }).getByRole('listitem');
  await expect(cadangan).toHaveCount(10);
  const kode = await cadangan.allTextContents();
  await page.getByRole('button', { name: 'Sudah saya simpan' }).click();
  await expect(page.getByText(/^Menyala\. Tersisa 10 kode cadangan/)).toBeVisible();
  return { kunci, kode };
}
