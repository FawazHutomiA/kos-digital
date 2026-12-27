'use client';

import { useQuery } from '@tanstack/react-query';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { Suspense } from 'react';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { periksaTransaksi, type StatusTransaksi } from '@/lib/api';
import { rupiah } from '@/lib/bangunan';
import { api, pesanGalat } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../kerangka';

const TEKS: Record<StatusTransaksi, string> = {
  menunggu: 'belum diterima. Bila Anda sudah membayar, hasilnya muncul di sini dalam beberapa saat.',
  lunas: 'sudah diterima.',
  kedaluwarsa: 'melewati batas waktunya. Tidak ada uang yang masuk.',
  batal: 'dibatalkan. Tidak ada uang yang masuk.',
  gagal: 'gagal. Coba lagi atau pilih cara lain.',
};

/**
 * Hasil setelah pengguna kembali dari Midtrans. Alamat halaman ini bisa ditulis
 * siapa saja, jadi hasilnya selalu ditanyakan ke API.
 */
export function HasilBayar() {
  return (
    <Suspense>
      <Hasil />
    </Suspense>
  );
}

function Hasil() {
  const { id: organisasi } = useKos();
  const router = useRouter();
  const path = usePathname();
  const transaksi = useSearchParams().get('order_id');
  const segarkan = useSegarkan(organisasi);
  const { data, error } = useQuery({
    queryKey: ['transaksi', organisasi, transaksi],
    enabled: Boolean(transaksi),
    queryFn: async () => {
      const { data } = await periksaTransaksi({ ...api, path: { organisasi, transaksi: transaksi ?? '' } });
      if (data.status !== 'menunggu') segarkan();
      return data;
    },
    // Paling lama sekitar dua menit. Setelah itu kabar dari Midtrans tetap dicatat API.
    refetchInterval: ({ state }) => (state.data?.status === 'menunggu' && state.dataUpdateCount < 24 ? 5000 : false),
  });
  if (!transaksi) return null;
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  return (
    <div
      role="status"
      className={`flex flex-wrap items-center justify-between gap-3 rounded-lg px-4 py-3 ${data?.status === 'lunas' ? 'bg-lunas-muda text-lunas' : 'bg-aksen-muda'}`}
    >
      <p className="min-w-0 flex-1 basis-60 font-medium">
        {data
          ? `${data.percobaan ? 'Percobaan' : 'Pembayaran'} ${rupiah(data.jumlah)} ${TEKS[data.status]}`
          : 'Memeriksa pembayaran Anda'}
      </p>
      {data && <Tombol onClick={() => router.replace(path)}>Tutup</Tombol>}
    </div>
  );
}
