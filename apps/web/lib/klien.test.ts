import { expect, test } from 'vitest';
import { galatKolom, galatUmum, pesanGalat, TIDAK_TERHUBUNG, tujuanAman } from './klien';

test('pesan dari API ditampilkan apa adanya', () => {
  expect(pesanGalat({ kode: 'layanan_terganggu', pesan: 'Coba lagi.' })).toBe('Coba lagi.');
});

test('kegagalan lain tidak membocorkan rincian teknis', () => {
  for (const galat of [new TypeError('fetch failed'), '<html>502</html>', null, {}]) {
    expect(pesanGalat(galat)).toBe(TIDAK_TERHUBUNG);
  }
});

test('kegagalan satu isian tidak ditampilkan dua kali', () => {
  const galat = { kode: 'isian_salah', pesan: 'Isi nama.', kolom: 'nama' };
  expect(galatKolom(galat, 'nama')).toBe('Isi nama.');
  expect(galatKolom(galat, 'email')).toBeUndefined();
  expect(galatUmum(galat)).toBeUndefined();
  expect(galatUmum({ kode: 'bentrok', pesan: 'Sudah ada.' })).toBe('Sudah ada.');
  expect(galatUmum(null)).toBeUndefined();
});

test('setelah masuk hanya diarahkan ke halaman sendiri', () => {
  expect(tujuanAman('/undangan')).toBe('/undangan');
  expect(tujuanAman('/kos/019b-abc/anggota')).toBe('/kos/019b-abc/anggota');
  expect(tujuanAman('/kos/a?kamar=019b-c&barang=kamar_mandi')).toBe('/kos/a?kamar=019b-c&barang=kamar_mandi');
  for (const ke of [null, '', 'https://jahat.id', '//jahat.id', '/\\jahat.id', '/a?b=//c', 'javascript:alert(1)']) {
    expect(tujuanAman(ke)).toBe('/kos');
  }
});
