import { expect, type Page, test } from '@playwright/test';
import { daftar, orangLain, SANDI, tambahProperti, tidakMelebar } from './bantu';

const kanvas = (page: Page) => page.locator('canvas').filter({ visible: true });
/** Label di dalam gambar. Pembaca layar memakai daftar di sampingnya. */
const label = (page: Page, teks: string) =>
  page.locator('[aria-hidden=true]').getByText(teks, { exact: true }).filter({ visible: true });
const judul = (page: Page, name: string) => page.getByRole('heading', { name, exact: true });

/** Gambar kosong hanya punya satu warna. */
async function jumlahWarna(page: Page) {
  const png = (await kanvas(page).screenshot()).toString('base64');
  return page.evaluate(async (isi) => {
    const gambar = await createImageBitmap(new Blob([Uint8Array.from(atob(isi), (h) => h.charCodeAt(0))]));
    const papan = new OffscreenCanvas(gambar.width, gambar.height).getContext('2d');
    if (!papan) throw new Error('kanvas 2D tidak tersedia');
    papan.drawImage(gambar, 0, 0);
    return new Set(new Uint32Array(papan.getImageData(0, 0, gambar.width, gambar.height).data.buffer)).size;
  }, png);
}

test('bangunan mengikuti data kamar, dan alamatnya bisa dibagikan', async ({ page, browser }) => {
  const email = await daftar(page);
  await tambahProperti(page, 'Melati', 2, 1);
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(label(page, '101')).toBeVisible();
  await expect(label(page, '201')).toBeVisible();
  expect(await jumlahWarna(page)).toBeGreaterThan(50);
  expect(await tidakMelebar(page)).toBe(true);

  // Kamar baru langsung ada di bangunan, tanpa memuat ulang halaman.
  await page.getByRole('link', { name: 'Kamar', exact: true }).click();
  await page.getByRole('button', { name: 'Tambah kamar' }).click();
  await page.getByLabel('Nomor kamar').fill('B-7');
  await page.getByRole('button', { name: 'Tambah', exact: true }).click();
  await expect(page.getByRole('link', { name: /^B-7/ })).toBeVisible();
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(label(page, 'B-7')).toBeVisible();

  // Klik pada gambarnya, bukan pada labelnya.
  await page.getByRole('link', { name: 'Lantai 2' }).click();
  await expect(page).toHaveURL(/\?lantai=2$/);
  await expect(label(page, '101')).toHaveCount(0);
  await expect(label(page, '201')).toBeVisible();
  const [kotak, tulisan] = [await kanvas(page).boundingBox(), await label(page, '201').boundingBox()];
  if (!kotak || !tulisan) throw new Error('bangunan tidak punya ukuran');
  await kanvas(page).click({
    position: { x: tulisan.x + tulisan.width / 2 - kotak.x, y: tulisan.y - kotak.y - 12 },
  });
  await expect(judul(page, 'Kamar 201')).toBeVisible();
  await label(page, 'Kasur').click();
  await expect(page).toHaveURL(/\?kamar=[\w-]+&barang=kasur$/);
  await expect(page.getByRole('list', { name: 'Riwayat Kasur' })).toContainText('Tanggal pasang belum diisi');

  // Penerima tautan masuk dulu, lalu sampai di barang yang sama.
  const tamu = await orangLain(browser, page.url());
  await tamu.getByLabel('Email atau nomor HP').fill(email);
  await tamu.getByLabel('Kata sandi', { exact: true }).fill(SANDI);
  await tamu.getByRole('button', { name: 'Masuk' }).click();
  await expect(tamu.getByRole('list', { name: 'Riwayat Kasur' })).toBeVisible();
  expect(tamu.url()).toBe(page.url());

  await page.goBack();
  await page.goBack();
  await expect(judul(page, 'Lantai 2')).toBeVisible();
});

test('semua fungsi bangunan bisa dipakai dengan papan ketik', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 1, 5);
  await page.getByRole('link', { name: 'Bangunan 3D' }).press('Enter');
  // Halaman sebelumnya juga punya tautan bernama 101.
  await page.getByRole('region', { name: 'Daftar kamar' }).getByRole('link', { name: /^101/ }).press('Enter');
  await expect(judul(page, 'Kamar 101')).toBeFocused();
  await page.getByRole('link', { name: 'Kasur', exact: true }).press('Enter');
  await expect(page.getByRole('list', { name: 'Riwayat Kasur' })).toBeVisible();

  const simulasi = page.getByRole('region', { name: 'Simulasi' });
  await simulasi.getByRole('radio', { name: 'Sesuai tipe kamar' }).press('ArrowDown');
  await expect(simulasi.getByRole('radio', { name: 'Meja kerja lebar' })).toBeChecked();
  await expect(simulasi.getByLabel('Sewa per bulan')).toHaveValue('1.600.000');
  await simulasi.getByRole('slider').press('ArrowRight');
  await expect(simulasi).toContainText('Terisi 11 bulan dalam setahun');
  await expect(simulasi).toContainText('Rp16.700.000');
  await simulasi.getByLabel('Sewa per bulan').fill('banyak');
  await expect(simulasi).toContainText('Isi angka dalam rupiah');
  await expect(simulasi).not.toContainText('Sisa setelah modal');

  await page.getByRole('link', { name: 'Kembali ke lantai 1' }).press('Enter');
  await expect(judul(page, 'Lantai 1')).toBeFocused();
  // Simulasi tidak mengubah data.
  await page.getByRole('link', { name: 'Kamar', exact: true }).click();
  await expect(page.getByRole('link', { name: /^101/ })).toContainText('Rp1.500.000');
});

test('tanpa 3D, denah 2D dipakai dengan fungsi yang sama', async ({ page }) => {
  await page.addInitScript(() => {
    const asli = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, jenis: string, ...sisa: unknown[]) {
      return jenis.startsWith('webgl') ? null : Reflect.apply(asli, this, [jenis, ...sisa]);
    } as typeof asli;
  });
  await daftar(page);
  await tambahProperti(page, 'Melati', 2, 2);
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(page.getByText('Perangkat ini tidak mendukung 3D')).toBeVisible();
  await label(page, '202').click();
  await expect(judul(page, 'Kamar 202')).toBeVisible();
  await label(page, 'Kasur').click();
  await expect(page.getByRole('list', { name: 'Riwayat Kasur' })).toBeVisible();
  await expect(page.locator('canvas')).toHaveCount(0);
  expect(await tidakMelebar(page)).toBe(true);
});

test('3D yang berhenti di tengah jalan diganti denah 2D', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(label(page, '101')).toBeVisible();
  await kanvas(page).evaluate((k: HTMLCanvasElement) =>
    k.getContext('webgl2')?.getExtension('WEBGL_lose_context')?.loseContext(),
  );
  await expect(page.getByText('Tampilan 3D berhenti di perangkat ini')).toBeVisible();
  await label(page, '101').click();
  await expect(judul(page, 'Kamar 101')).toBeVisible();
  await page.getByRole('button', { name: 'Tampilkan 3D' }).click();
  await expect(label(page, 'Kasur')).toBeVisible();
  await expect(kanvas(page)).toBeVisible();
});

test('100 kamar digambar dengan sedikit perintah', async ({ page }) => {
  await page.goto('/uji-3d');
  await expect(kanvas(page)).toBeVisible();
  await page.getByRole('button', { name: 'Mulai ukur' }).click();
  // Ketukan saat mengukur tidak boleh membuka satu kamar.
  const kotak = await kanvas(page).boundingBox();
  if (!kotak) throw new Error('kanvas tidak punya ukuran');
  await page.waitForTimeout(1_500);
  await page.mouse.click(kotak.x + kotak.width / 2, kotak.y + kotak.height / 2);
  const hasil = page.getByText(/perintah gambar/);
  await expect(hasil).toBeVisible({ timeout: 30_000 });
  // Kecepatan di mesin uji tidak mewakili ponsel, tetapi jumlah perintahnya sama di mana pun.
  const perintah = Number(/(\d+) perintah gambar/.exec(await hasil.innerText())?.[1]);
  expect(perintah).toBeGreaterThan(20);
  expect(perintah).toBeLessThan(130);
});
