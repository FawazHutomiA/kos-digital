import { type Browser, expect, type Page, test } from '@playwright/test';
import { bergabung, daftar, foto, hari, masukkan, menu, tambahProperti, tautan, tidakMelebar } from './bantu';

/** Sari tinggal sejak sepuluh hari lalu dan belum membayar. */
async function siapkan(page: Page, browser: Browser) {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await masukkan(page, '101', 'Sari Dewi', hari(-10));
  await page.getByRole('button', { name: 'Undang ke aplikasi' }).click();
  return bergabung(browser, await tautan(page), 'Sari');
}

const kotak = (page: Page) => page.getByRole('link', { name: /^Kotak masuk/ });

test('penghuni membayar dari beranda dan membaca pengumuman', async ({ page, browser, isMobile }) => {
  const penghuni = await siapkan(page, browser);
  if (isMobile) await penghuni.setViewportSize({ width: 360, height: 740 });

  // Kabar tentang halaman yang sedang dibuka langsung dianggap dibaca, jadi owner pindah dulu.
  await menu(page, 'Properti').click();
  await expect(page.getByRole('link', { name: /^Melati/ })).toBeVisible();

  // Kirim bukti dari beranda.
  const tagihan = penghuni.getByRole('region', { name: 'Tagihan', exact: true });
  await expect(tagihan).toContainText('Menunggak');
  await tagihan.getByRole('link', { name: 'Bayar dan kirim bukti' }).click();
  await penghuni.getByRole('button', { name: 'Kirim bukti transfer' }).click();
  await penghuni.getByLabel(/^Foto|^Bukti/).setInputFiles(await foto(penghuni));
  await penghuni.getByRole('button', { name: 'Kirim', exact: true }).click();
  await expect(penghuni.getByText('Menunggu pengesahan').filter({ visible: true }).first()).toBeVisible();
  expect(await tidakMelebar(penghuni)).toBe(true);

  // Owner mendapat kabarnya, lalu membukanya dari kotak masuk.
  await page.reload();
  await expect(kotak(page)).toHaveAccessibleName('Kotak masuk, 1 kabar baru');
  await kotak(page).click();
  await page.getByRole('link', { name: /Pembayaran menunggu pengesahan/ }).click();
  await expect(kotak(page)).toHaveAccessibleName('Kotak masuk');

  // Pengumuman terkirim sekali walaupun tombolnya diketuk dua kali.
  await menu(page, 'Pengumuman').click();
  await page.getByRole('button', { name: 'Buat pengumuman' }).click();
  await page.getByLabel('Judul').fill('Air mati besok');
  await page.getByRole('button', { name: 'Kirim ke penghuni' }).click();
  await expect(page.getByLabel('Isi', { exact: true })).toHaveAccessibleDescription('Tulis pengumumannya.');
  await page.getByLabel('Isi', { exact: true }).fill('Pukul 08.00 sampai 12.00.\nMohon tampung air.');
  await page.getByRole('button', { name: 'Kirim ke penghuni' }).dblclick();
  const daftarnya = page.getByRole('region', { name: 'Pengumuman' }).getByRole('listitem');
  await expect(daftarnya).toHaveCount(1);
  await expect(daftarnya).toContainText('Dibaca 0 dari 1 penghuni');

  await penghuni.reload();
  await menu(penghuni, 'Kamar saya').click();
  await expect(kotak(penghuni)).toHaveAccessibleName('Kotak masuk, 1 kabar baru');
  await penghuni.getByRole('link', { name: /^Air mati besok/ }).click();
  await expect(penghuni.getByText('Mohon tampung air.').filter({ visible: true })).toBeVisible();
  await expect(kotak(penghuni)).toHaveAccessibleName('Kotak masuk');
  await expect(penghuni.getByRole('button', { name: 'Tarik pengumuman' })).toHaveCount(0);

  await page.reload();
  await expect(daftarnya).toContainText('Dibaca 1 dari 1 penghuni');
  await page.getByRole('button', { name: 'Tarik pengumuman' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Tarik pengumuman' }).click();
  await expect(page.getByText('Belum ada pengumuman')).toBeVisible();
  await penghuni.reload();
  await expect(penghuni.getByText('Belum ada pengumuman').filter({ visible: true })).toBeVisible();
});

test('jadwal pengingat bisa diatur owner', async ({ page }) => {
  await daftar(page);
  await tambahProperti(page, 'Melati');
  await page.getByRole('link', { name: 'Pengaturan' }).click();
  const formulir = page.getByRole('form', { name: 'Pengingat tagihan' });
  await expect(formulir.getByRole('checkbox', { checked: true })).toHaveCount(4);
  await formulir.getByRole('checkbox', { name: '7 hari sebelum' }).uncheck();
  await formulir.getByLabel('Jam pengingat').selectOption('18.00');
  await formulir.getByRole('button', { name: 'Simpan pengingat' }).click();
  await expect(formulir.getByText('Tersimpan')).toBeVisible();
  await page.reload();
  await expect(formulir.getByRole('checkbox', { checked: true })).toHaveCount(3);
  await expect(formulir.getByLabel('Jam pengingat')).toHaveValue('18');
});

// Tampilnya pemberitahuan diuji di lib/pekerja.test.ts.
test('push dinyalakan, dicoba, lalu dimatikan', async ({ page }) => {
  // Browser uji tidak punya izin dan layanan push, jadi keduanya ditiru.
  await page.addInitScript(() => {
    Object.defineProperty(Notification, 'permission', { get: () => 'granted' });
    Notification.requestPermission = async () => 'granted';
    const bait = (b64: string) => Uint8Array.from(atob(b64), (h) => h.charCodeAt(0)).buffer;
    const buat = async () => {
      const pasangan = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, true, ['deriveBits']);
      const kunci = await crypto.subtle.exportKey('raw', pasangan.publicKey);
      const isi = {
        endpoint: `http://127.0.0.1:3199/${crypto.randomUUID()}`,
        p256dh: btoa(String.fromCharCode(...new Uint8Array(kunci))),
        auth: btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(16)))),
      };
      localStorage.setItem('push-uji', JSON.stringify(isi));
    };
    const baca = () => {
      const isi = JSON.parse(localStorage.getItem('push-uji') ?? 'null');
      return (
        isi && {
          endpoint: isi.endpoint,
          getKey: (nama: 'p256dh' | 'auth') => bait(isi[nama]),
          unsubscribe: async () => {
            localStorage.removeItem('push-uji');
            return true;
          },
        }
      );
    };
    PushManager.prototype.getSubscription = async () => baca();
    PushManager.prototype.subscribe = async () => {
      await buat();
      return baca();
    };
  });
  await daftar(page);
  await page.goto('/akun');
  await page.getByRole('button', { name: 'Nyalakan', exact: true }).click();
  await expect(page.getByText('Menyala', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Kirim percobaan' }).click();
  await expect(page.getByText(/^Percobaan terkirim/)).toBeVisible();
  expect(await tidakMelebar(page)).toBe(true);

  await page.getByRole('button', { name: 'Matikan', exact: true }).click();
  await expect(page.getByText('Belum menyala')).toBeVisible();
});

test('bisa dipasang dan punya halaman tanpa koneksi', async ({ page, context, request }) => {
  const manifes = await (await request.get('/manifest.webmanifest')).json();
  expect(manifes).toMatchObject({ display: 'standalone', start_url: '/kos' });
  for (const { src } of manifes.icons) expect((await request.get(src)).status(), src).toBe(200);

  await page.goto('/masuk');
  await expect(page.locator('link[rel="apple-touch-icon"]')).toHaveCount(1);
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready;
    if (!navigator.serviceWorker.controller) {
      await new Promise((siap) => navigator.serviceWorker.addEventListener('controllerchange', siap, { once: true }));
    }
  });
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Tidak ada koneksi' })).toBeVisible();
  await context.setOffline(false);
  await page.getByRole('button', { name: 'Coba lagi' }).click();
  await expect(page.getByLabel('Email atau nomor HP')).toBeVisible();
});
