import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import type { KeadaanPaket } from '../lib/api';
import { rupiah } from '../lib/bangunan';
import { daftar, menu, nyalakanDuaLangkah, orangLain, tambahProperti, tidakMelebar } from './bantu';

/** Konfigurasi uji sudah memastikan databasenya sementara dan ada di komputer ini. */
async function jadiAdmin(page: Page) {
  const email = await daftar(page);
  execFileSync(join(import.meta.dirname, '../../../target/debug/kos-api'), ['admin', email]);
  // Kata sandi saja tidak cukup untuk seorang admin.
  await page.goto('/admin');
  await page.getByRole('link', { name: 'Buka halaman Akun' }).click();
  await nyalakanDuaLangkah(page);
  await expect(page.getByText('Wajib untuk admin platform')).toBeVisible();
  await page.goto('/admin');
  await page.getByLabel('Petunjuk transfer').fill('Transfer ke Bank Uji 000-111.');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(page.getByText('Tersimpan.')).toBeVisible();
}

const paket = (page: Page, nama: string) => page.getByRole('listitem', { name: `Paket ${nama}` });

test('harga di halaman depan sama dengan server', async ({ page }) => {
  await daftar(page);
  const organisasi = page.url().split('/').pop();
  const jawaban = await page.request.get(`/api/v1/organisasi/${organisasi}/langganan`);
  const { pilihan }: KeadaanPaket = await jawaban.json();
  await page.goto('/');
  expect(pilihan.map((p) => p.paket)).toEqual(['gratis', 'dasar', 'pro']);
  for (const p of pilihan) {
    const kartu = paket(page, `${p.paket[0]?.toUpperCase()}${p.paket.slice(1)}`);
    await expect(kartu).toContainText(rupiah(p.harga_kamar));
    if (p.harga_minimum > 0) await expect(kartu).toContainText(`paling sedikit ${rupiah(p.harga_minimum)}`);
  }
  expect(await tidakMelebar(page)).toBe(true);
});

test('owner memilih paket, admin mengesahkan, dan bantuan hanya dengan izin', async ({ page, browser }) => {
  const admin = await orangLain(browser, '/');
  await jadiAdmin(admin);
  const email = await daftar(page);
  const alamat = page.url();
  await tambahProperti(page, 'Melati', 1, 2);

  await menu(page, 'Langganan').click();
  await expect(page.getByText('Pro, masa coba')).toBeVisible();
  await page.getByRole('button', { name: 'Pilih paket Dasar' }).click();
  await page.getByLabel('Untuk berapa bulan').selectOption('3');
  await page.getByRole('button', { name: 'Buat tagihan' }).click();
  const tagihan = page.getByRole('region', { name: 'Tagihan langganan' });
  await expect(tagihan).toContainText('Rp180.000');
  await expect(tagihan).toContainText('Bank Uji 000-111');
  await page.getByRole('button', { name: 'Saya sudah transfer' }).click();
  await expect(page.getByLabel('Nama pemilik rekening')).toHaveAttribute('aria-invalid', 'true');
  await page.getByLabel('Nama pemilik rekening').fill('Rini');
  await page.getByRole('button', { name: 'Saya sudah transfer' }).click();
  await expect(tagihan).toContainText('sedang diperiksa');
  expect(await tidakMelebar(page)).toBe(true);

  // Tanpa izin, admin hanya mengenal nama kos dan kontak ownernya.
  await admin.goto(alamat);
  await expect(admin.getByText('Halaman tidak ditemukan')).toBeVisible();
  await admin.goto('/admin');
  await admin.getByLabel('Cari nama atau kontak').fill(email);
  const pelanggan = admin.getByRole('region', { name: 'Pelanggan' }).getByRole('listitem', { name: 'Kos Rini' });
  await expect(pelanggan).toHaveCount(1);
  await expect(pelanggan).toContainText('2 kamar');
  await expect(admin.getByRole('link', { name: /Buka kos ini/ })).toHaveCount(0);
  expect(await tidakMelebar(admin)).toBe(true);
  // Uji lain berjalan bersamaan, jadi tagihannya dicari dari nomornya.
  const nomor = (await tagihan.getByRole('heading', { name: /^Tagihan/ }).textContent())?.split(' ')[1];
  await admin
    .getByRole('listitem', { name: `Kos Rini, ${nomor}` })
    .getByRole('button', { name: 'Uang sudah masuk' })
    .click();
  await admin.getByRole('dialog').getByRole('button', { name: 'Uang sudah masuk' }).click();
  await expect(pelanggan).toContainText('Paket Dasar');

  await page.getByRole('link', { name: /^Kotak masuk/ }).click();
  await page.getByRole('link', { name: /Paket Dasar sudah aktif/ }).click();
  await expect(paket(page, 'Dasar')).toContainText('Paket Anda');
  const unduh = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Unduh semua data' }).click();
  expect((await unduh).suggestedFilename()).toMatch(/^data-kos-.*\.zip$/);
  await menu(page, 'Laporan').click();
  await expect(page.getByText('Paket Pro menambah')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Unduh CSV' })).toHaveCount(0);

  await menu(page, 'Langganan').click();
  await page.getByRole('button', { name: 'Izinkan' }).click();
  await expect(page.getByText(/^Diizinkan sampai/)).toBeVisible();
  await admin.goto(alamat);
  await expect(admin.getByText(/Anda membuka kos ini sebagai tim Tom Kos/)).toBeVisible();
  await expect(admin.getByRole('link', { name: /^Melati/ })).toBeVisible();
  await expect(admin.getByRole('link', { name: 'Asisten' })).toHaveCount(0);
  await page.reload();
  const catatan = page.getByRole('list', { name: 'Yang dibuka tim Tom Kos' });
  await expect(catatan).toContainText('Bu Rini melihat properti dan kamar');
  await expect(catatan).not.toContainText('mencoba');
  await page.getByRole('button', { name: 'Hentikan sekarang' }).click();
  await expect(page.getByRole('button', { name: 'Izinkan' })).toBeVisible();
  await admin.goto(alamat);
  await expect(admin.getByText('Halaman tidak ditemukan')).toBeVisible();
});

test('kos kecil bisa memilih gratis, dan batasnya dijelaskan', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 5);
  await menu(page, 'Langganan').click();
  await page.getByRole('button', { name: 'Pilih paket Gratis' }).click();
  await expect(paket(page, 'Gratis')).toContainText('Paket Anda');
  await menu(page, 'Laporan').click();
  await expect(page.getByText('Laporan ada di paket Dasar dan Pro')).toBeVisible();
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await page.getByRole('button', { name: 'Tambah kamar' }).click();
  await page.getByLabel('Nomor kamar').fill('B-7');
  await page.getByRole('button', { name: 'Tambah', exact: true }).click();
  await expect(page.getByText(/Paket Gratis paling banyak 5 kamar/)).toBeVisible();
});

test('kos yang langganannya berakhir menunjukkan jalan keluarnya', async ({ page }) => {
  await daftar(page);
  await page.route('**/api/v1/auth/saya', async (r) => {
    const jawaban = await r.fetch();
    const isi = await jawaban.json();
    for (const o of isi.organisasi) o.terkunci = true;
    await r.fulfill({ response: jawaban, json: isi });
  });
  await page.reload();
  await page.getByRole('link', { name: 'memilih paket' }).click();
  await expect(page.getByRole('heading', { name: 'Pilih paket' })).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);
});
