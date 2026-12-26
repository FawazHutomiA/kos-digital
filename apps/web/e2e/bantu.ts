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
  await page.getByRole('link', { name: 'Tambah properti' }).click();
  await page.getByLabel('Nama properti').fill(nama);
  await page.getByLabel('Jumlah lantai').fill(String(lantai));
  await page.getByLabel('Kamar per lantai').fill(String(kamar));
  await page.getByLabel('Panjang (meter)').fill(String(panjang));
  await page.getByLabel('Harga sewa per bulan').fill('1.500.000');
  await page.getByRole('button', { name: 'Buat properti' }).click();
  await expect(page.getByRole('heading', { name: nama })).toBeVisible();
}
