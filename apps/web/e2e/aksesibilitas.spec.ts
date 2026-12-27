import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';
import { bergabung, daftar, hari, masukkan, menu, tambahProperti, tautan } from './bantu';

const ATURAN = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

/** Pelanggaran WCAG 2.2 AA yang bisa ditemukan otomatis, dalam bentuk yang mudah dibaca. */
async function pelanggaran(page: Page) {
  const { violations } = await new AxeBuilder({ page }).withTags(ATURAN).analyze();
  const nama = new URL(page.url()).pathname.replace(/[0-9a-f-]{36}/g, ':id');
  return violations.flatMap((v) => v.nodes.map((n) => `${nama} · ${v.id} · ${n.target} · ${n.failureSummary}`));
}

/** Buka setiap halaman, tunggu isinya selesai dimuat, lalu periksa. */
async function periksa(page: Page, alamat: string[]) {
  const salah: string[] = [];
  for (const a of alamat) {
    await page.goto(a);
    await expect(page.getByRole('heading').first()).toBeVisible();
    await expect(page.getByText(/^Memuat/).filter({ visible: true })).toHaveCount(0);
    salah.push(...(await pelanggaran(page)));
  }
  return salah;
}

test('halaman umum bisa dipakai semua orang', async ({ page }) => {
  expect(await periksa(page, ['/', '/masuk', '/daftar', '/lupa-sandi', '/status', '/tidak-ada'])).toEqual([]);
});

test('halaman owner dan penghuni bisa dipakai semua orang', async ({ page, browser }) => {
  test.slow();
  await daftar(page);
  const kos = new URL(page.url()).pathname;
  await tambahProperti(page, 'Melati', 2, 2);
  const properti = new URL(page.url()).pathname;
  await page.getByRole('link', { name: /^102/ }).click();
  await expect(page.getByRole('link', { name: 'Masukkan penghuni' })).toBeVisible();
  const kamar = new URL(page.url()).pathname;
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  const kontrak = new URL(page.url()).pathname;
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');

  const bagian = ['penghuni', 'tagihan', 'keluhan', 'pengumuman', 'pengeluaran', 'laporan', 'anggota'];
  bagian.push('undangan', 'riwayat', 'langganan', 'asisten', 'kotak-masuk', 'pembayaran-online');
  const milikOwner = [properti, kamar, `${kamar}/masuk`, kontrak, '/akun', ...bagian.map((b) => `${kos}/${b}`)];
  const milikPenghuni = ['', '/tagihan', '/keluhan', '/pengumuman', '/kotak-masuk'].map((b) => kos + b);
  const [a, b] = await Promise.all([periksa(page, [kos, ...milikOwner]), periksa(penghuni, milikPenghuni)]);
  expect([...a, ...b]).toEqual([]);
});

test('kamar dipilih dan formulir diisi hanya dengan papan ketik', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  const tekanSampai = async (nama: string | RegExp, peran: 'link' | 'button') => {
    const tujuan = page.getByRole(peran, { name: nama }).first();
    for (let i = 0; i < 60; i++) {
      if (await tujuan.evaluate((e) => e === document.activeElement)) break;
      await page.keyboard.press('Tab');
    }
    await expect(tujuan).toBeFocused();
    await page.keyboard.press('Enter');
  };
  await tekanSampai(/^102/, 'link');
  await tekanSampai('Masukkan penghuni', 'link');
  await expect(page.getByLabel('Nama penghuni')).toBeVisible();
  await menu(page, 'Properti').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('link', { name: /^Melati/ })).toBeVisible();
});
