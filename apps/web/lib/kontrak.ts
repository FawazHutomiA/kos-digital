import type { Tahap } from './api';

export const NAMA_PERIODE: Record<number, string> = {
  1: 'Setiap bulan',
  3: 'Setiap 3 bulan',
  6: 'Setiap 6 bulan',
  12: 'Setiap tahun',
};

/** Kontrak yang menempati kamar, termasuk yang baru akan mulai. */
export const menempati = (t: Tahap) => t === 'akan_masuk' || t === 'aktif' || t === 'akan_keluar';

const teks = (t: Date) => t.toISOString().slice(0, 10);

export function tambahHari(iso: string, hari: number): string {
  const t = new Date(`${iso}T00:00:00Z`);
  t.setUTCDate(t.getUTCDate() + hari);
  return teks(t);
}

/** Tanggal yang sama beberapa bulan kemudian. 31 Januari ditambah sebulan menjadi akhir Februari. */
export function tambahBulan(iso: string, bulan: number): string {
  const [tahun = 0, bulanKe = 1, hari = 1] = iso.split('-').map(Number);
  const terakhir = new Date(Date.UTC(tahun, bulanKe - 1 + bulan + 1, 0)).getUTCDate();
  return teks(new Date(Date.UTC(tahun, bulanKe - 1 + bulan, Math.min(hari, terakhir))));
}

/** Kalimat tentang masa sewa yang hampir atau sudah habis. Kosong bila masih lama. */
export function masaSewa(sisa: number | null): string | undefined {
  if (sisa === null || sisa > 30) return undefined;
  if (sisa < 0) return `Masa sewa lewat ${-sisa} hari`;
  return sisa === 0 ? 'Masa sewa habis hari ini' : `Masa sewa habis ${sisa} hari lagi`;
}
