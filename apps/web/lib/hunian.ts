import type { Hunian } from './api';

type Warna = { tepi: string; alas: string };

/**
 * Warna kamar di gambar bangunan. Hijau, kuning, dan merah disimpan untuk status
 * pembayaran. Artinya selalu ada di keterangan warna dan di daftar kamar.
 */
export const WARNA_HUNIAN: Record<Hunian | 'lain', Warna> = {
  kosong: { tepi: '#8d97a5', alas: '#e6e4de' },
  dipesan: { tepi: '#149090', alas: '#bfe3e0' },
  terisi: { tepi: '#2f4cc0', alas: '#b9c6f3' },
  akan_kosong: { tepi: '#7f9ff0', alas: '#dde6fc' },
  /** Kamar yang bukan milik penghuni yang membukanya. */
  lain: { tepi: '#b7bdc6', alas: '#d3d7dc' },
};

export const SEMUA_HUNIAN: Hunian[] = ['kosong', 'dipesan', 'terisi', 'akan_kosong'];
