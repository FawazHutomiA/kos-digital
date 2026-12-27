import type { Jenis, Kategori, ZonaWaktu } from './api';

export const NAMA_BARANG: Record<Jenis, string> = {
  ac: 'AC',
  kipas: 'Kipas angin',
  kasur: 'Kasur',
  lemari: 'Lemari',
  meja: 'Meja',
  kamar_mandi: 'Kamar mandi dalam',
  lampu: 'Lampu',
};

export const NAMA_KATEGORI: Record<Kategori, string> = {
  servis: 'Servis',
  listrik: 'Listrik',
  air: 'Air',
  internet: 'Internet',
  kebersihan: 'Kebersihan',
  gaji: 'Gaji',
  pajak: 'Pajak dan izin',
  barang: 'Beli barang',
  lain: 'Lain-lain',
};

export const SEMUA_BARANG = Object.keys(NAMA_BARANG) as Jenis[];

export const NAMA_ZONA: Record<ZonaWaktu, string> = {
  wib: 'WIB, misalnya Jakarta',
  wita: 'WITA, misalnya Denpasar',
  wit: 'WIT, misalnya Jayapura',
};

const RUPIAH = new Intl.NumberFormat('id-ID', { style: 'currency', currency: 'IDR', maximumFractionDigits: 0 });
const ANGKA = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2, useGrouping: false });
const TANGGAL = new Intl.DateTimeFormat('id-ID', { dateStyle: 'long', timeZone: 'UTC' });

/** `Intl` memberi spasi setelah Rp, sedangkan penulisan baku tidak. */
export const rupiah = (nilai: number) => RUPIAH.format(nilai).replace(/\s/g, '');

export const meter = (cm: number) => ANGKA.format(cm / 100);

/** Isi awal kolom harga, misalnya `1.500.000`. */
export const isianHarga = (nilai: number | null | undefined) => (nilai == null ? '' : rupiah(nilai).slice(2));

/** Tanggal tanpa jam, misalnya `2026-01-31`. */
export const tanggal = (iso: string) => TANGGAL.format(new Date(`${iso}T00:00:00Z`));

const BULAN = new Intl.DateTimeFormat('id-ID', { month: 'long', year: 'numeric', timeZone: 'UTC' });

/** `2026-12` menjadi `Desember 2026`. */
export const namaBulan = (bulan: string) => BULAN.format(new Date(`${bulan}-01T00:00:00Z`));

/** Umur barang dalam tahun dan bulan penuh. */
export function umur(dipasang: string, hariIni: string): string {
  const [t0 = 0, b0 = 0, h0 = 0] = dipasang.split('-').map(Number);
  const [t1 = 0, b1 = 0, h1 = 0] = hariIni.split('-').map(Number);
  const bulan = (t1 - t0) * 12 + b1 - b0 - (h1 < h0 ? 1 : 0);
  if (bulan < 1) return 'kurang dari sebulan';
  const bagian = [
    [Math.floor(bulan / 12), 'tahun'],
    [bulan % 12, 'bulan'],
  ];
  return bagian
    .filter(([n]) => n)
    .map((b) => b.join(' '))
    .join(' ');
}

/**
 * Teks yang tidak terbaca menjadi -1. Nilai itu selalu di luar batas, sehingga API
 * menolaknya dengan pesan yang sama seperti angka yang terlalu kecil atau besar.
 */
const TIDAK_TERBACA = -1;

export const bacaBulat = (teks: string) => (/^\d{1,4}$/.test(teks.trim()) ? Number(teks) : TIDAK_TERBACA);

/** "3", "3,5", atau "3.5" meter menjadi sentimeter. */
export const bacaMeter = (teks: string) =>
  /^\d{1,2}([.,]\d{1,2})?$/.test(teks.trim()) ? Math.round(Number(teks.replace(',', '.')) * 100) : TIDAK_TERBACA;

/** "1500000", "1.500.000", atau "Rp 1.500.000". */
export function bacaRupiah(teks: string) {
  const angka = teks.replace(/^\s*rp\.?/i, '').replace(/[.\s]/g, '');
  return /^\d{1,12}$/.test(angka) ? Number(angka) : TIDAK_TERBACA;
}

/** "105, 106 107" menjadi tiga nomor. */
export const bacaNomor = (teks: string) => teks.split(/[\s,;]+/).filter(Boolean);
