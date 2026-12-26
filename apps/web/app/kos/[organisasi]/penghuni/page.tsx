'use client';

import { DaftarKontrak } from '@/komponen/daftar-kontrak';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import type { RingkasKontrak } from '@/lib/api';
import { pesanGalat } from '@/lib/klien';
import { useDaftarKontrak, useProperti } from '@/lib/kos';
import { useKos } from '../kerangka';

export default function PenghuniHalaman() {
  const { id: organisasi } = useKos();
  const { data, error } = useDaftarKontrak(organisasi);
  const properti = useProperti(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat penghuni" />;
  if (data.length === 0) {
    return (
      <Kosong judul="Belum ada penghuni">Buka kamar yang kosong di menu Properti, lalu tekan Masukkan penghuni.</Kosong>
    );
  }
  const bagian = (judul: string, pilih: (k: RingkasKontrak) => boolean) => {
    const isi = data.filter(pilih);
    if (isi.length === 0) return null;
    return (
      <section aria-label={judul}>
        <h2 className="mb-3 font-bold text-lg">
          {judul} ({isi.length})
        </h2>
        <DaftarKontrak
          organisasi={organisasi}
          kontrak={isi}
          namaProperti={(id) => properti.data?.find((p) => p.id === id)?.nama}
        />
      </section>
    );
  };
  return (
    <div className="grid gap-8">
      {bagian('Menunggu persetujuan', (k) => k.tahap === 'usulan')}
      {bagian('Akan masuk', (k) => k.tahap === 'akan_masuk')}
      {bagian('Sekarang tinggal', (k) => k.tahap === 'aktif' || k.tahap === 'akan_keluar')}
      {bagian('Pernah tinggal', (k) => k.tahap === 'selesai')}
      {bagian('Dibatalkan', (k) => k.tahap === 'batal')}
    </div>
  );
}
