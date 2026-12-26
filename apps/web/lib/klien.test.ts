import { expect, test } from 'vitest';
import { pesanGalat, TIDAK_TERHUBUNG } from './klien';

test('pesan dari API ditampilkan apa adanya', () => {
  expect(pesanGalat({ kode: 'layanan_terganggu', pesan: 'Coba lagi.' })).toBe('Coba lagi.');
});

test('kegagalan lain tidak membocorkan rincian teknis', () => {
  for (const galat of [new TypeError('fetch failed'), '<html>502</html>', null, {}]) {
    expect(pesanGalat(galat)).toBe(TIDAK_TERHUBUNG);
  }
});
