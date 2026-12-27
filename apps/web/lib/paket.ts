import type { KeadaanLangganan, Paket } from './api';
import { rupiah } from './bangunan';

type RincianPaket = { nama: string; hargaKamar: number; hargaMinimum: number; untuk: string; isi: string[] };

/**
 * Harga dan isi paket untuk halaman depan, yang dibaca sebelum orang punya akun. Yang berlaku adalah
 * angka di server. Uji browser menggagalkan harga yang berbeda dari server.
 */
export const PAKET: Record<Paket, RincianPaket> = {
  gratis: {
    nama: 'Gratis',
    hargaKamar: 0,
    hargaMinimum: 0,
    untuk: 'Untuk kos kecil yang diurus sendiri',
    isi: ['Sampai 5 kamar', 'Tanpa penjaga', '10 pertanyaan asisten sebulan'],
  },
  dasar: {
    nama: 'Dasar',
    hargaKamar: 6_000,
    hargaMinimum: 60_000,
    untuk: 'Untuk kos dengan satu penjaga',
    isi: ['Jumlah kamar tidak dibatasi', '1 penjaga', 'Laporan bulanan', '1 pertanyaan asisten per kamar sebulan'],
  },
  pro: {
    nama: 'Pro',
    hargaKamar: 10_000,
    hargaMinimum: 150_000,
    untuk: 'Untuk beberapa lokasi dan banyak penjaga',
    isi: [
      'Jumlah kamar tidak dibatasi',
      'Jumlah penjaga tidak dibatasi',
      'Laporan lengkap dengan tren dan unduhan',
      '5 pertanyaan asisten per kamar sebulan',
    ],
  },
};

export const SEMUA_PAKET = Object.keys(PAKET) as Paket[];

/** Ada di semua paket. */
export const ISI_SEMUA_PAKET = [
  'Bangunan dan kamar 3D',
  'Portal penghuni',
  'Tagihan, denda, dan kuitansi',
  'Keluhan dan riwayat barang',
  'Unduh semua data kapan saja',
];

export const KEADAAN: Record<KeadaanLangganan, string> = {
  coba: 'Masa coba',
  aktif: 'Aktif',
  tenggang: 'Sudah habis, masih berjalan',
  berakhir: 'Berakhir, hanya bisa dibaca',
};

export const hargaPaket = (paket: Paket) => {
  const { hargaKamar, hargaMinimum } = PAKET[paket];
  return hargaKamar === 0
    ? { utama: 'Rp0', ket: 'Selamanya' }
    : { utama: rupiah(hargaKamar), ket: `per kamar sebulan, paling sedikit ${rupiah(hargaMinimum)}` };
};

const BAGIAN: Record<string, string> = {
  properti: 'properti dan kamar',
  kamar: 'sebuah kamar',
  kontrak: 'penghuni dan kontraknya',
  tagihan: 'tagihan',
  pembayaran: 'pembayaran',
  keluhan: 'keluhan',
  pengeluaran: 'pengeluaran',
  'saran-ganti': 'saran penggantian barang',
  pengumuman: 'pengumuman',
  anggota: 'anggota',
  undangan: 'undangan',
  riwayat: 'riwayat',
  laporan: 'laporan',
  langganan: 'langganan',
  bantuan: 'izin bantuan',
  notifikasi: 'kotak masuk',
  ai: 'asisten',
};

/** `GET /kontrak/{kontrak}` menjadi kalimat untuk owner. */
export function yangDibuka(rute: string): string {
  const [metode, jalur = ''] = rute.split(' ');
  const bagian = jalur.split('/')[1] ?? '';
  if (metode === 'GET' && BAGIAN[bagian]) return `melihat ${BAGIAN[bagian]}`;
  return metode === 'GET' ? `mencoba membuka ${jalur}` : `mencoba mengubah ${BAGIAN[bagian] ?? jalur}, dan ditolak`;
}
