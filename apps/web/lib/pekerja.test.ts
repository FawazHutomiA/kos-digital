import { readFileSync } from 'node:fs';
import { beforeEach, expect, test, vi } from 'vitest';

const kode = readFileSync(new URL('../public/sw.js', import.meta.url), 'utf8');
const ASAL = 'https://kos.example';

type Peristiwa = Record<string, unknown> & { waitUntil: (p: Promise<unknown>) => void };
const penangan: Record<string, (e: Peristiwa) => void> = {};
const tampilkan = vi.fn(async () => {});
const openWindow = vi.fn(async () => {});
const matchAll = vi.fn(async (): Promise<unknown[]> => []);

/** Jalankan satu peristiwa sampai semua pekerjaannya selesai. */
async function terjadi(nama: string, isi: Record<string, unknown>) {
  const tugas: Promise<unknown>[] = [];
  penangan[nama]?.({ ...isi, waitUntil: (p) => tugas.push(p) });
  await Promise.all(tugas);
}

beforeEach(() => {
  vi.clearAllMocks();
  const self = {
    location: { origin: ASAL },
    addEventListener: (nama: string, f: (e: Peristiwa) => void) => {
      penangan[nama] = f;
    },
    registration: { showNotification: tampilkan },
    clients: { matchAll, openWindow },
  };
  new Function('self', kode)(self);
});

test('pemberitahuan menampilkan kabarnya, dan kabar yang rusak tetap tampil', async () => {
  const isi = { judul: 'Tagihan kamar 101', isi: 'Melati', url: '/kos/a/tagihan', id: 'x' };
  await terjadi('push', { data: { json: () => isi } });
  expect(tampilkan).toHaveBeenLastCalledWith(
    'Tagihan kamar 101',
    expect.objectContaining({ body: 'Melati', tag: 'x', data: { url: '/kos/a/tagihan' } }),
  );
  const rusak = () => {
    throw new SyntaxError();
  };
  await terjadi('push', { data: { json: rusak } });
  expect(tampilkan).toHaveBeenLastCalledWith('Kabar baru dari kos', expect.objectContaining({ data: { url: '/kos' } }));
});

test('ketukan membuka halamannya, di jendela yang sudah ada bila bisa', async () => {
  const ketuk = (url: string) => terjadi('notificationclick', { notification: { close: vi.fn(), data: { url } } });
  await ketuk('/kos/a/tagihan');
  expect(openWindow).toHaveBeenCalledExactlyOnceWith(`${ASAL}/kos/a/tagihan`);

  const jendela = { focused: false, focus: vi.fn(async () => {}), navigate: vi.fn(async () => {}) };
  matchAll.mockResolvedValue([jendela]);
  await ketuk('/kos/a/pengumuman');
  expect(jendela.focus).toHaveBeenCalled();
  expect(jendela.navigate).toHaveBeenCalledWith(`${ASAL}/kos/a/pengumuman`);

  await ketuk('https://jahat.example/');
  expect(openWindow).toHaveBeenCalledTimes(1);
  expect(jendela.navigate).toHaveBeenCalledTimes(1);
});
