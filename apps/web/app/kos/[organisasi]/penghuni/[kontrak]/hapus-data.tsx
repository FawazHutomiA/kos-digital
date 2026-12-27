'use client';

import { useMutation } from '@tanstack/react-query';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { PesanGalat } from '@/komponen/pesan';
import { hapusPenghuni, type RincianKontrak } from '@/lib/api';
import { api, pesanGalat } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../kerangka';

/** Penghapusan data pribadi, setelah orangnya tidak tinggal di sini lagi. */
export function HapusData({ kontrak: k }: { kontrak: RincianKontrak }) {
  const { id: organisasi, peran, bantuan } = useKos();
  const segarkan = useSegarkan(organisasi);
  const orang = k.data_penghuni;
  const hapus = useMutation({
    mutationFn: () => hapusPenghuni({ ...api, path: { organisasi, penghuni: orang.id } }),
    onSuccess: segarkan,
  });
  const selesai = k.tahap === 'selesai' || k.tahap === 'batal';
  if (peran !== 'owner' || bantuan || (!selesai && !orang.minta_hapus)) return null;
  return (
    <div className="mt-4 grid justify-items-start gap-3">
      {orang.minta_hapus && (
        <p className="rounded-lg bg-segera-muda px-4 py-3 font-medium text-segera">
          Orang ini sudah menghapus akunnya, dan meminta data pribadinya di sini ikut dihapus.
          {!selesai && ' Datanya bisa dihapus setelah kontraknya selesai.'}
        </p>
      )}
      {hapus.error && <PesanGalat>{pesanGalat(hapus.error)}</PesanGalat>}
      {selesai && (
        <Konfirmasi
          tombol="Hapus data pribadi"
          judul={`Hapus data pribadi ${k.nama}?`}
          sibuk={hapus.isPending}
          onSetuju={() => hapus.mutate()}
        >
          Nama, nomor HP, wali, dan bukti transfernya dihapus untuk selamanya. Kontrak dan jumlah uangnya tetap ada di
          pembukuan Anda, tanpa nama.
        </Konfirmasi>
      )}
    </div>
  );
}
