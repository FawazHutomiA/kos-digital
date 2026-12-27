'use client';

import { useQuery } from '@tanstack/react-query';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import { riwayat } from '@/lib/api';
import { waktuWib } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { useKos } from '../kerangka';

const AKSI: Record<string, string> = {
  data_diimpor: 'mengimpor',
  laporan_diunduh: 'mengunduh laporan',
  organisasi_dibuat: 'membuat usaha kos',
  properti_dibuat: 'menambah properti',
  properti_diatur: 'mengubah pengaturan',
  tipe_dibuat: 'menambah tipe kamar',
  tipe_diatur: 'mengubah tipe kamar',
  tipe_dihapus: 'menghapus tipe kamar',
  kamar_ditambah: 'menambah kamar',
  kamar_diatur: 'mengubah kamar',
  kamar_diarsipkan: 'mengarsipkan kamar',
  kamar_dipulihkan: 'memulihkan kamar',
  barang_diatur: 'mengubah tanggal pasang',
  barang_diganti: 'mencatat penggantian',
  kontrak_dibuat: 'mencatat penghuni baru di',
  kontrak_diusulkan: 'mengusulkan penghuni untuk',
  kontrak_disetujui: 'menyetujui penghuni di',
  kontrak_dibatalkan: 'membatalkan penghuni di',
  kontrak_diperpanjang: 'memperpanjang kontrak',
  kontrak_dipindah: 'memindahkan penghuni dari',
  kontrak_selesai: 'menyelesaikan kontrak',
  jaminan_diatur: 'mengubah uang jaminan',
  rencana_keluar_dicatat: 'mencatat rencana keluar',
  rencana_keluar_dihapus: 'menghapus rencana keluar',
  penghuni_diatur: 'mengubah data seorang penghuni',
  penghuni_dihapus: 'menghapus data pribadi seorang penghuni',
  akun_dihapus: 'menghapus akunnya sendiri',
  kos_ditutup: 'menjadwalkan penghapusan kos ini pada',
  penutupan_dibatalkan: 'membatalkan penutupan kos',
  pembayaran_dicatat: 'mencatat pembayaran',
  pembayaran_diajukan: 'mengirim pembayaran yang menunggu pengesahan untuk',
  pembayaran_disahkan: 'mengesahkan pembayaran',
  pembayaran_ditolak: 'menolak pembayaran',
  pembayaran_dibatalkan: 'membatalkan pembayaran',
  pembayaran_ditarik: 'menarik pembayaran yang diajukan untuk',
  pembayaran_online: 'membayar online untuk',
  uang_dikembalikan: 'mengembalikan uang untuk',
  midtrans_disambungkan: 'menyambungkan akun Midtrans',
  midtrans_dilepas: 'melepaskan akun Midtrans',
  selisih_dibereskan: 'membereskan selisih pembayaran online',
  tagihan_dibatalkan: 'membatalkan tagihan',
  denda_dihapus: 'menghapus denda',
  aturan_tagihan_diatur: 'mengubah aturan tagihan',
  keluhan_dibuat: 'melaporkan masalah di',
  keluhan_dikerjakan: 'mulai mengerjakan keluhan',
  keluhan_dibereskan: 'membereskan keluhan',
  keluhan_selesai: 'menutup keluhan',
  keluhan_dibuka_lagi: 'membuka lagi keluhan',
  servis_dicatat: 'mencatat servis',
  pengeluaran_dicatat: 'mencatat pengeluaran',
  pengeluaran_dibatalkan: 'membatalkan pengeluaran',
  harga_barang_diatur: 'mengubah harga barang baru di',
  undangan_dibuat: 'membuat undangan untuk',
  undangan_dibatalkan: 'membatalkan undangan',
  undangan_diterima: 'bergabung sebagai',
  anggota_diatur: 'mengubah tugas',
  akses_dicabut: 'mencabut akses',
  tautan_sandi_dibuat: 'membuat tautan kata sandi untuk',
  kata_sandi_diganti: 'mengganti kata sandinya',
  data_diekspor: 'mengunduh semua data kos',
  paket_dipilih: 'memilih paket',
  langganan_ditagih: 'membuat tagihan langganan paket',
  langganan_dibayar: 'mengirim pembayaran langganan',
  langganan_dibatalkan: 'membatalkan tagihan langganan',
  bantuan_diizinkan: 'mengizinkan akses bantuan selama',
  bantuan_dihentikan: 'menghentikan akses bantuan',
};

export default function RiwayatHalaman() {
  const { id: organisasi } = useKos();
  const { data, error } = useQuery({
    queryKey: ['kos', organisasi, 'riwayat'],
    queryFn: async ({ signal }) => (await riwayat({ ...api, signal, path: { organisasi } })).data,
  });
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat riwayat" />;
  return (
    <>
      <p className="mb-3 text-redam">Seratus perubahan terakhir. Catatan ini tidak bisa diubah atau dihapus.</p>
      <ol className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
        {data.map((c) => (
          <li key={c.id} className="py-3">
            <p>
              <strong>{c.pelaku}</strong> {AKSI[c.aksi] ?? c.aksi} {c.sasaran}
            </p>
            <time dateTime={c.waktu} className="text-redam">
              {waktuWib(c.waktu)}
            </time>
          </li>
        ))}
      </ol>
    </>
  );
}
