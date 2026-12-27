import { expect, test } from 'vitest';
import type { Kiriman } from './api';
import { bacaAliran, type Pesan, riwayat, terapkan } from './asisten';
import { bacaSorot } from './denah';

const kosong: Pesan = { id: '1', dariSaya: false, teks: '', kartu: [] };

test('kiriman yang terpotong di tengah huruf tetap terbaca utuh', async () => {
  const kiriman: Kiriman[] = [
    { jenis: 'teks', teks: 'Dua kamar – ' },
    { jenis: 'teks', teks: 'kosong é' },
    { jenis: 'selesai', periksa_angka: false, terpotong: false },
  ];
  const isi = new TextEncoder().encode(`:\n\n${kiriman.map((k) => `data: ${JSON.stringify(k)}\n\n`).join('')}`);
  for (const potong of [1, 7, isi.length]) {
    const aliran = new ReadableStream<Uint8Array>({
      start(c) {
        for (let i = 0; i < isi.length; i += potong) c.enqueue(isi.slice(i, i + potong));
        c.close();
      },
    });
    const hasil = [];
    for await (const k of bacaAliran(aliran)) hasil.push(k);
    expect(hasil).toEqual(kiriman);
  }
});

test('pengantar sebelum data dibuka tidak ikut menjadi jawaban', () => {
  const kiriman: Kiriman[] = [
    { jenis: 'teks', teks: 'Saya cek dulu.' },
    { jenis: 'ulang' },
    { jenis: 'alat', nama: 'daftar_tagihan' },
    { jenis: 'teks', teks: 'Tidak ada.' },
    { jenis: 'selesai', periksa_angka: true, terpotong: false },
  ];
  expect(kiriman.reduce(terapkan, kosong)).toMatchObject({
    teks: 'Tidak ada.',
    proses: undefined,
    periksaAngka: true,
  });
});

test('jawaban yang gagal tidak dikirim lagi sebagai riwayat', () => {
  const pesan = [
    { ...kosong, dariSaya: true, teks: 'Halo' },
    { ...kosong, teks: 'Setengah', galat: 'Putus' },
  ];
  expect(riwayat(pesan)).toEqual([{ dari_saya: true, teks: 'Halo' }]);
});

test('sorotan mengabaikan kamar dari bangunan lain', () => {
  expect(bacaSorot(new URLSearchParams('sorot=b,x'), [{ id: 'a' }, { id: 'b' }])).toEqual(['b']);
  expect(bacaSorot(new URLSearchParams(), [{ id: 'a' }])).toEqual([]);
});
