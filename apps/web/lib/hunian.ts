import type { Hunian, Kamar, StatusBayar } from './api';

export type NamaWarna = Hunian | StatusBayar | 'rusak' | 'beres' | 'lain';

/** Yang ditunjukkan warna kamar di gambar bangunan. */
export type Mode = 'pembayaran' | 'keluhan' | 'hunian';

/** Hijau, kuning, dan merah hanya untuk pembayaran. Artinya selalu ada di keterangan warna dan di daftar kamar. */
export const WARNA: Record<NamaWarna, { tepi: string; alas: string }> = {
  menunggak: { tepi: '#c8321f', alas: '#f5bfb6' },
  segera: { tepi: '#d99a00', alas: '#fae3a0' },
  lunas: { tepi: '#1f8a4c', alas: '#b9e3c8' },
  kosong: { tepi: '#8d97a5', alas: '#e6e4de' },
  dipesan: { tepi: '#149090', alas: '#bfe3e0' },
  terisi: { tepi: '#2f4cc0', alas: '#b9c6f3' },
  akan_kosong: { tepi: '#7f9ff0', alas: '#dde6fc' },
  rusak: { tepi: '#6a3fa0', alas: '#d5c3ec' },
  beres: { tepi: '#8d97a5', alas: '#e6e4de' },
  /** Kamar milik orang lain, atau yang tidak sedang disorot. */
  lain: { tepi: '#b7bdc6', alas: '#d3d7dc' },
};

/** Urutan di keterangan warna. */
export const SEMUA_WARNA = Object.keys(WARNA).filter((w) => w !== 'lain') as Exclude<NamaWarna, 'lain'>[];

export function warnaKamar(k: Pick<Kamar, 'hunian' | 'pembayaran' | 'keluhan'>, mode: Mode): NamaWarna {
  if (!k.hunian) return 'lain';
  if (mode === 'keluhan') return k.keluhan > 0 ? 'rusak' : 'beres';
  return mode === 'hunian' ? k.hunian : (k.pembayaran ?? 'kosong');
}
