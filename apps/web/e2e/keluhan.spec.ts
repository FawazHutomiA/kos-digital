import { expect, type Page, test } from '@playwright/test';
import { bergabung, daftar, foto, hari, masukkan, menu, tambahProperti, tautan, tidakMelebar } from './bantu';

const perjalanan = (page: Page) => page.getByRole('region', { name: 'Perjalanan' }).getByRole('listitem');

test('keluhan dari 3D sampai dibuka lagi, dengan servis yang terhitung sekali', async ({ page, browser }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati', 1, 2);
  await menu(page, 'Undangan').click();
  await page.getByRole('checkbox', { name: 'Melati' }).check();
  await page.getByRole('button', { name: 'Buat undangan' }).click();
  const penjaga = await bergabung(browser, await tautan(page), 'Pak Joko');
  await expect(penjaga.getByRole('region', { name: 'Tugas' })).toContainText('Tidak ada keluhan');
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  const penghuni = await bergabung(browser, await tautan(page), 'Sari');

  // Penghuni memilih barangnya di bangunan 3D.
  await penghuni.getByRole('link', { name: 'Lihat kamar 101 di bangunan 3D' }).click();
  const kamar = penghuni.getByRole('region', { name: 'Kamar 101' });
  await kamar.getByRole('link', { name: 'Kasur' }).click();
  await kamar.getByRole('link', { name: 'Laporkan masalah' }).click();
  await expect(penghuni.getByLabel('Barang')).toHaveValue(/.+/);
  await expect(penghuni.getByLabel('Barang').locator('option:checked')).toHaveText('Kasur');
  await expect(penghuni.getByLabel('Tempat').locator('option')).toHaveText(['Area bersama', 'Kamar 101']);
  await penghuni.getByLabel('Masalahnya').fill('Pegasnya patah');
  const palsu = { name: 'foto.png', mimeType: 'text/plain', buffer: Buffer.from('bukan gambar') };
  await penghuni.getByLabel(/^Foto/).setInputFiles(palsu);
  await penghuni.getByRole('button', { name: 'Kirim laporan' }).click();
  await expect(penghuni.getByLabel(/^Foto/)).toHaveAccessibleDescription(/Pakai foto JPEG/);
  await penghuni.getByLabel(/^Foto/).setInputFiles(await foto(penghuni));
  await penghuni.getByRole('button', { name: 'Kirim laporan' }).dblclick();
  await expect(penghuni.getByRole('heading', { name: 'Kasur' })).toBeVisible();
  await expect(perjalanan(penghuni)).toHaveCount(1);
  await expect(penghuni.getByRole('region', { name: 'Servis' })).toHaveCount(0);
  expect(await tidakMelebar(penghuni)).toBe(true);
  const alamat = (await penghuni.getByRole('link', { name: 'Lihat foto' }).getAttribute('href')) ?? '';
  expect((await penghuni.request.get(alamat)).headers()['content-type']).toBe('image/jpeg');

  // Laporan kedua dari formulir yang sama tidak dianggap kiriman ulang.
  await menu(penghuni, 'Keluhan').click();
  await penghuni.getByRole('link', { name: 'Laporkan masalah' }).filter({ visible: true }).click();
  await penghuni.getByLabel('Tempat').filter({ visible: true }).selectOption({ label: 'Area bersama' });
  await penghuni.getByLabel('Masalahnya').filter({ visible: true }).fill('Lampu tangga mati');
  await penghuni.getByRole('button', { name: 'Kirim laporan' }).click();
  await expect(penghuni.getByText('Lampu tangga mati').filter({ visible: true })).toBeVisible();
  await menu(penghuni, 'Keluhan').click();
  const baru = penghuni.getByRole('region', { name: 'Belum dikerjakan' });
  await expect(baru.getByRole('listitem')).toHaveCount(2);

  // Penjaga mulai dari tugasnya, dan gambar bangunannya menandai kamar itu.
  await penjaga.reload();
  await expect(penjaga.getByRole('region', { name: 'Tugas' }).getByRole('listitem')).toHaveCount(2);
  await penjaga.getByRole('link', { name: /^Melati/ }).click();
  await penjaga.getByRole('link', { name: 'Bangunan 3D' }).click();
  await expect(penjaga.getByRole('radio', { name: 'Keluhan' })).toBeChecked();
  const arti = penjaga.getByRole('list', { name: 'Arti warna' }).getByRole('listitem');
  await expect(arti).toHaveText(['Ada keluhan', 'Tidak ada keluhan']);
  await menu(penjaga, 'Properti').click();
  await penjaga
    .getByRole('region', { name: 'Tugas' })
    .getByRole('link', { name: /Pegasnya patah/ })
    .click();
  await penjaga.getByRole('button', { name: 'Mulai kerjakan' }).click();
  await penjaga.getByRole('button', { name: 'Catat servis' }).click();
  await penjaga.getByLabel('Yang dikerjakan').fill('Ganti pegas');
  await penjaga.getByLabel('Biaya (rupiah)').fill('250.000');
  await penjaga.getByRole('button', { name: 'Simpan' }).click();
  await expect(penjaga.getByLabel('Foto nota')).toHaveAccessibleDescription('Lampirkan foto notanya.');
  await penjaga.getByLabel('Foto nota').setInputFiles(await foto(penjaga));
  await penjaga.getByRole('button', { name: 'Simpan' }).dblclick();
  const servis = penjaga.getByRole('region', { name: 'Servis' });
  await expect(servis).toContainText('Rp250.000');
  await expect(servis.getByRole('listitem')).toHaveCount(1);
  await penjaga.getByRole('button', { name: 'Sudah dibereskan' }).click();
  await penjaga.getByLabel(/^Catatan/).fill('Pegas baru');
  await penjaga.getByRole('button', { name: 'Simpan' }).click();
  await expect(perjalanan(penjaga)).toHaveCount(3);
  await expect(penjaga.getByText('Menunggu Sari memastikan.')).toBeVisible();
  await expect(penjaga.getByRole('button', { name: 'Tutup keluhan' })).toHaveCount(0);
  expect(await tidakMelebar(penjaga)).toBe(true);

  await penghuni.reload();
  await penghuni
    .getByRole('region', { name: 'Menunggu konfirmasi pelapor' })
    .getByRole('link', { name: /Pegasnya patah/ })
    .click();
  await penghuni.getByRole('button', { name: 'Ya, sudah beres' }).click();
  await expect(perjalanan(penghuni)).toHaveCount(4);
  await penghuni.getByRole('button', { name: 'Buka lagi' }).click();
  await penghuni.getByLabel('Apa yang belum beres').fill('Berbunyi lagi');
  await penghuni.getByRole('button', { name: 'Buka lagi keluhan' }).click();
  await expect(perjalanan(penghuni)).toHaveCount(5);
  await expect(perjalanan(penghuni).last()).toContainText('Berbunyi lagi');

  // Biaya servis sudah ada di pengeluaran tanpa dicatat lagi.
  await menu(page, 'Pengeluaran').click();
  const buku = page.getByRole('region', { name: 'Pengeluaran sebulan' });
  await expect(buku).toContainText('Jumlah Rp250.000');
  await page.getByRole('button', { name: 'Catat pengeluaran' }).click();
  await page.getByLabel('Jumlah (rupiah)').fill('100.000');
  await page.getByLabel('Keterangan').fill('Token listrik');
  await page.getByRole('button', { name: 'Simpan' }).click();
  await expect(buku).toContainText('Jumlah Rp350.000');
  await buku
    .getByRole('listitem')
    .filter({ hasText: 'Token listrik' })
    .getByRole('button', { name: 'Batalkan' })
    .click();
  await page.getByLabel('Alasan').fill('Salah catat');
  await page.getByRole('button', { name: 'Batalkan pengeluaran' }).click();
  await expect(buku).toContainText('Jumlah Rp250.000');
  expect(await tidakMelebar(page)).toBe(true);
});

test('saran ganti muncul setelah biaya servis melewati batas', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Pengaturan' }).click();
  await page.getByLabel('Kasur (rupiah)').fill('1.000.000');
  await page.getByRole('button', { name: 'Simpan harga barang' }).click();
  await expect(page.getByText('Tersimpan')).toBeVisible();
  await menu(page, 'Properti').click();
  await page.getByRole('link', { name: /^Melati/ }).click();
  await page.getByRole('link', { name: /^101/ }).click();
  const kasur = page.getByRole('region', { name: 'Barang' }).getByRole('listitem', { name: 'Kasur' });
  for (const [ke, biaya] of ['150.000', '150.000', '50.000', '1'].entries()) {
    // Tiga kali servis dengan biaya tepat 35% belum cukup.
    await expect(kasur.getByText('Sebaiknya diganti')).toHaveCount(0);
    await kasur.getByRole('button', { name: 'Catat servis' }).click();
    await kasur.getByLabel('Yang dikerjakan').fill(`Servis ${ke + 1}`);
    await kasur.getByLabel('Biaya (rupiah)').fill(biaya);
    await kasur.getByRole('button', { name: 'Simpan' }).click();
    await expect(kasur).toContainText(`${ke + 1} kali servis setahun terakhir`);
  }
  await expect(kasur.getByText('Sebaiknya diganti')).toBeVisible();
  await menu(page, 'Keluhan').click();
  await expect(page.getByRole('region', { name: 'Sebaiknya diganti' })).toContainText('Kasur kamar 101');
  expect(await tidakMelebar(page)).toBe(true);
});
