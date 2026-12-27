import { expect, test } from '@playwright/test';
import { angka, daftar, orangLain, SANDI, tambahProperti, tidakMelebar } from './bantu';

test('penjaga bergabung lewat tautan, bekerja, lalu aksesnya dicabut', async ({ page, browser }) => {
  await daftar(page);
  await expect(page.getByText('Belum ada properti')).toBeVisible();
  for (const nama of ['Melati', 'Mawar']) await tambahProperti(page, nama);

  await page.getByRole('link', { name: 'Undangan' }).click();
  await page.getByRole('radio', { name: /Penjaga/ }).check();
  await page.getByRole('checkbox', { name: 'Melati' }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  await expect(page.getByRole('img', { name: /Kode QR/ })).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);
  const tautan = await page.getByLabel('Tautan', { exact: true }).inputValue();

  const diminta: string[] = [];
  const penjaga = await orangLain(browser, 'about:blank');
  penjaga.on('request', (r) => diminta.push(r.url()));
  await penjaga.goto(tautan);
  await expect(penjaga.getByText('Anda diundang ke Kos Rini sebagai penjaga.')).toBeVisible();
  const token = tautan.split('#')[1] ?? '';
  expect(token).toHaveLength(43);
  // Token tidak pernah menjadi bagian alamat yang dikirim, dan hilang dari kolom alamat.
  expect(diminta.filter((u) => u.split('#')[0]?.includes(token))).toEqual([]);
  expect(penjaga.url()).not.toContain(token);

  await penjaga.getByLabel('Nama Anda').fill('Pak Joko');
  await penjaga.getByLabel('Nomor HP').fill('0812');
  await penjaga.getByLabel('Buat kata sandi').fill(SANDI);
  await penjaga.getByRole('button', { name: 'Buat akun dan bergabung' }).click();
  await expect(penjaga.getByLabel('Nomor HP')).toHaveAccessibleDescription(/nomor HP yang benar/);
  const hp = `0812${angka()}`;
  await penjaga.getByLabel('Nomor HP').fill(hp);
  await penjaga.getByRole('button', { name: 'Buat akun dan bergabung' }).click();

  await expect(penjaga.getByText('Melati')).toBeVisible();
  await expect(penjaga.getByText('Mawar')).toBeHidden();
  await expect(penjaga.getByRole('link', { name: 'Anggota' })).toBeHidden();

  const kedua = await orangLain(browser, tautan);
  await expect(kedua.getByRole('alert').filter({ hasText: 'sudah dipakai atau kedaluwarsa' })).toBeVisible();

  await page.getByRole('link', { name: 'Anggota' }).click();
  const kartu = page.getByRole('listitem', { name: 'Pak Joko' });
  await expect(kartu.getByText('Harga sewa dan nominal tagihan disembunyikan.')).toBeVisible();
  await kartu.getByRole('button', { name: 'Atur tugas' }).click();
  await kartu.getByRole('checkbox', { name: 'Mawar' }).check();
  await kartu.getByRole('button', { name: 'Simpan' }).click();
  await expect(kartu.getByText('Mawar, Melati')).toBeVisible();
  await penjaga.reload();
  await expect(penjaga.getByText('Mawar')).toBeVisible();

  await kartu.getByRole('button', { name: 'Cabut akses' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cabut akses' }).click();
  await expect(kartu).toBeHidden();
  await penjaga.reload();
  await expect(penjaga.getByRole('heading', { name: 'Masuk', exact: true })).toBeVisible();

  await page.getByRole('link', { name: 'Riwayat' }).click();
  await expect(page.getByText('Bu Rini mencabut akses Pak Joko')).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);
});

test('keluar menutup halaman, dan masuk membukanya lagi', async ({ page }) => {
  const email = await daftar(page);
  const alamatKos = page.url();
  await page.getByRole('link', { name: 'Bu Rini' }).click();
  await expect(page.getByText('Perangkat ini', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Keluar' }).click();
  await expect(page.getByRole('heading', { name: 'Masuk', exact: true })).toBeVisible();

  await page.goto(alamatKos);
  await page.getByLabel('Email atau nomor HP').fill(email);
  await page.getByLabel('Kata sandi', { exact: true }).fill('kata-sandi-salah');
  await page.getByRole('button', { name: 'Masuk' }).click();
  await expect(page.getByText('Email, nomor HP, atau kata sandi salah.')).toBeVisible();
  await page.getByLabel('Kata sandi', { exact: true }).fill(SANDI);
  await page.getByRole('button', { name: 'Masuk' }).click();
  await expect(page).toHaveURL(alamatKos);
  await expect(page.getByRole('heading', { name: 'Kos Rini' })).toBeVisible();
});

test('kos milik orang lain tidak terbuka', async ({ page, browser }) => {
  await daftar(page);
  await expect(page).toHaveURL(/\/kos\/.+/);
  const lain = await browser.newContext();
  const asing = await lain.newPage();
  await daftar(asing);
  await asing.goto(page.url());
  await expect(asing.getByText('Halaman tidak ditemukan')).toBeVisible();
});

test('akun yang sudah ada bergabung ke kos lain, lalu memilih kosnya', async ({ page, browser }) => {
  await daftar(page);
  await page.getByRole('link', { name: 'Undangan' }).click();
  await page.getByRole('radio', { name: /Penjaga/ }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  const tautan = await page.getByLabel('Tautan', { exact: true }).inputValue();

  const lain = await browser.newContext();
  const kedua = await lain.newPage();
  await daftar(kedua);
  await kedua.goto(tautan);
  await kedua.getByRole('button', { name: 'Bergabung sebagai Bu Rini' }).click();
  await expect(kedua.getByRole('heading', { name: 'Kos saya' })).toBeVisible();
  await expect(kedua.getByRole('link', { name: /Kos Rini/ })).toHaveCount(2);
});

test('di HP lambat, isi halaman tetap cocok dengan kiriman server', async ({ page }) => {
  await daftar(page);
  const galat: string[] = [];
  page.on('pageerror', (e) => galat.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 5 });
  for (let i = 0; i < 4; i++) {
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Kos Rini' })).toBeVisible();
  }
  expect(galat).toEqual([]);
});
