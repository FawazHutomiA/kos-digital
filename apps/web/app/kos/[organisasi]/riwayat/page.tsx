'use client';

import { useQuery } from '@tanstack/react-query';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import { riwayat } from '@/lib/api';
import { waktuWib } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { useKos } from '../kerangka';

const AKSI: Record<string, string> = {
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
  undangan_dibuat: 'membuat undangan untuk',
  undangan_dibatalkan: 'membatalkan undangan',
  undangan_diterima: 'bergabung sebagai',
  anggota_diatur: 'mengubah tugas',
  akses_dicabut: 'mencabut akses',
  tautan_sandi_dibuat: 'membuat tautan kata sandi untuk',
  kata_sandi_diganti: 'mengganti kata sandinya',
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
