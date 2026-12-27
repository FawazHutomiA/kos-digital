// Pekerja latar: pemberitahuan dan halaman saat tidak ada sinyal.
// Data kos tidak pernah disimpan di sini, karena satu HP bisa dipakai beberapa orang.

const SIMPANAN = 'tom-kos-1';
const LURING = '/luring.html';

self.addEventListener('install', (e) => {
  e.waitUntil(
    caches
      .open(SIMPANAN)
      .then((c) => c.add(new Request(LURING, { cache: 'reload' })))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (e) => {
  const lama = async () => {
    const nama = await caches.keys();
    await Promise.all(nama.filter((n) => n !== SIMPANAN).map((n) => caches.delete(n)));
    await self.registration.navigationPreload?.enable();
    await self.clients.claim();
  };
  e.waitUntil(lama());
});

self.addEventListener('fetch', (e) => {
  if (e.request.mode !== 'navigate') return;
  const buka = async () => {
    try {
      return (await e.preloadResponse) ?? (await fetch(e.request));
    } catch {
      return (await caches.match(LURING)) ?? Response.error();
    }
  };
  e.respondWith(buka());
});

self.addEventListener('push', (e) => {
  let isi = {};
  try {
    isi = e.data?.json() ?? {};
  } catch {
    // Browser tetap wajib menampilkan sesuatu.
  }
  e.waitUntil(
    self.registration.showNotification(isi.judul ?? 'Kabar baru dari kos', {
      body: isi.isi ?? 'Buka Tom Kos untuk membacanya.',
      tag: isi.id,
      lang: 'id',
      icon: '/ikon/192.png',
      badge: '/ikon/lencana.png',
      data: { url: isi.url ?? '/kos' },
    }),
  );
});

self.addEventListener('notificationclick', (e) => {
  e.notification.close();
  const url = new URL(e.notification.data?.url ?? '/kos', self.location.origin);
  const buka = async () => {
    if (url.origin !== self.location.origin) return;
    const jendela = await self.clients.matchAll({ type: 'window' });
    const ada = jendela.find((j) => j.focused) ?? jendela[0];
    if (!ada) return self.clients.openWindow(url.href);
    await ada.focus();
    // Halaman yang belum dikendalikan pekerja ini tidak bisa diarahkan.
    return ada.navigate(url.href).catch(() => self.clients.openWindow(url.href));
  };
  e.waitUntil(buka());
});
