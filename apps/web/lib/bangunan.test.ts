import { expect, test } from 'vitest';
import { bacaBulat, bacaMeter, bacaNomor, bacaRupiah, isianHarga, meter, rupiah, tanggal, umur } from './bangunan';

test('meter dibaca dengan koma maupun titik', () => {
  expect(['3', '3,5', '3.25', ' 4 '].map(bacaMeter)).toEqual([300, 350, 325, 400]);
  expect(['', 'tiga', '-3', '3,555', '3 m'].map(bacaMeter)).toEqual([-1, -1, -1, -1, -1]);
});

test('rupiah dibaca dengan atau tanpa titik', () => {
  expect(['1500000', '1.500.000', 'Rp 1.500.000', '0'].map(bacaRupiah)).toEqual([1500000, 1500000, 1500000, 0]);
  expect(['', 'gratis', '-1', '1500000,00'].map(bacaRupiah)).toEqual([-1, -1, -1, -1]);
});

test('bilangan bulat dan daftar nomor', () => {
  expect(['4', '', '2,5', '99999'].map(bacaBulat)).toEqual([4, -1, -1, -1]);
  expect(bacaNomor(' 105, 106\n107;A-1 ')).toEqual(['105', '106', '107', 'A-1']);
  expect(bacaNomor(' ')).toEqual([]);
});

test('penulisan nilai', () => {
  expect(rupiah(1500000)).toBe('Rp1.500.000');
  expect([1500000, 0, null].map(isianHarga)).toEqual(['1.500.000', '0', '']);
  expect(meter(350)).toBe('3,5');
  expect(tanggal('2026-01-31')).toBe('31 Januari 2026');
});

test('umur barang dihitung dari bulan penuh', () => {
  const pada = (d: string) => umur(d, '2026-12-26');
  expect(pada('2026-11-27')).toBe('kurang dari sebulan');
  expect(pada('2026-11-26')).toBe('1 bulan');
  expect(pada('2025-12-26')).toBe('1 tahun');
  expect(pada('2024-09-30')).toBe('2 tahun 2 bulan');
});
