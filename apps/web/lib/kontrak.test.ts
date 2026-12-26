import { expect, test } from 'vitest';
import { masaSewa, tambahBulan, tambahHari } from './kontrak';

test('tanggal ditambah bulan dan hari', () => {
  expect(tambahBulan('2026-01-31', 1)).toBe('2026-02-28');
  expect(tambahBulan('2028-01-31', 1)).toBe('2028-02-29');
  expect(tambahBulan('2026-11-15', 3)).toBe('2027-02-15');
  expect(tambahHari('2026-12-31', 1)).toBe('2027-01-01');
  expect(tambahHari(tambahBulan('2026-02-01', 12), -1)).toBe('2027-01-31');
});

test('masa sewa hanya disebut bila sudah dekat', () => {
  expect(masaSewa(null)).toBeUndefined();
  expect(masaSewa(31)).toBeUndefined();
  expect(masaSewa(3)).toBe('Masa sewa habis 3 hari lagi');
  expect(masaSewa(0)).toBe('Masa sewa habis hari ini');
  expect(masaSewa(-2)).toBe('Masa sewa lewat 2 hari');
});
