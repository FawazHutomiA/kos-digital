'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useState } from 'react';
import { Lencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { batalkanPembayaran, type Metode, type Pembayaran, sahkanPembayaran } from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { waktuWib } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../kerangka';
import { Alasan } from './alasan';

const NAMA_METODE: Record<Metode, string> = {
  tunai: 'Tunai',
  transfer: 'Transfer',
  jaminan: 'Dipotong dari uang jaminan',
};

/** Dengan `kamar`, setiap baris menyebut siapa dan kamar mana yang membayar. */
export function DaftarPembayaran({ pembayaran, kamar = false }: { pembayaran: Pembayaran[]; kamar?: boolean }) {
  return (
    <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
      {pembayaran.map((p) => (
        <SatuPembayaran key={p.id} pembayaran={p} kamar={kamar} />
      ))}
    </ul>
  );
}

function SatuPembayaran({ pembayaran: p, kamar }: { pembayaran: Pembayaran; kamar: boolean }) {
  const { id: organisasi, peran } = useKos();
  const [tutup, setTutup] = useState(false);
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi, pembayaran: p.id };
  const sahkan = useMutation({ mutationFn: () => sahkanPembayaran({ ...api, path }), onSuccess: segarkan });
  const tarik = useMutation({
    mutationFn: () => batalkanPembayaran({ ...api, path, body: { alasan: null } }),
    onSuccess: segarkan,
  });
  const owner = peran === 'owner';
  const menunggu = p.status === 'menunggu';
  const bisaTutup = owner && (menunggu || p.status === 'sah');
  const jumlah = p.jumlah === null ? 'Pembayaran' : rupiah(p.jumlah);
  // Penjaga hanya bisa membuka berkas dari pembayaran yang nominalnya terlihat.
  const berkas = (jenis: 'kuitansi' | 'bukti') => `/api/v1/organisasi/${organisasi}/pembayaran/${p.id}/${jenis}`;
  const galat = sahkan.error ?? tarik.error;
  return (
    <li className="grid gap-3 py-4">
      <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div className="min-w-0">
          <p className="font-bold">{jumlah}</p>
          {kamar && (
            <Link
              href={`/kos/${organisasi}/penghuni/${p.kontrak}`}
              className="inline-flex min-h-11 items-center break-words font-semibold text-aksen underline"
            >
              {p.nama}, kamar {p.nomor}
            </Link>
          )}
          <p>
            {NAMA_METODE[p.metode]}, {tanggal(p.tanggal)}
          </p>
          <p className="break-words text-redam">
            Dicatat {p.dicatat_oleh}, {waktuWib(p.dicatat_pada)}
          </p>
          {p.kuitansi && <p className="text-redam">Kuitansi {p.kuitansi}</p>}
          {p.alasan && (
            <p className="break-words text-redam">
              {p.status === 'ditolak' ? 'Ditolak' : 'Dibatalkan'} {p.diputus_oleh}: {p.alasan}
            </p>
          )}
        </div>
        <Lencana ragam={p.status} />
      </div>
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      {tutup && bisaTutup ? (
        <Alasan
          judul={menunggu ? `Tolak ${jumlah}` : `Batalkan ${jumlah}`}
          teks={menunggu ? 'Tolak' : 'Batalkan pembayaran'}
          kirim={(alasan) => batalkanPembayaran({ ...api, path, body: { alasan } })}
          onTutup={() => setTutup(false)}
        />
      ) : (
        <div className="flex flex-wrap gap-3 empty:hidden">
          {owner && menunggu && (
            <Tombol ragam="utama" sibuk={sahkan.isPending} onClick={() => sahkan.mutate()}>
              Sahkan
            </Tombol>
          )}
          {p.ada_bukti && p.jumlah !== null && (
            <a href={berkas('bukti')} target="_blank" rel="noreferrer" className={kelasTombol()}>
              Lihat bukti
            </a>
          )}
          {p.kuitansi && p.jumlah !== null && (
            <a href={berkas('kuitansi')} target="_blank" rel="noreferrer" className={kelasTombol()}>
              Buka kuitansi
            </a>
          )}
          {bisaTutup && (
            <Tombol ragam="bahaya" onClick={() => setTutup(true)}>
              {menunggu ? 'Tolak' : 'Batalkan'}
            </Tombol>
          )}
          {!owner && menunggu && p.buatan_saya && (
            <Tombol ragam="bahaya" sibuk={tarik.isPending} onClick={() => tarik.mutate()}>
              Tarik kembali
            </Tombol>
          )}
        </div>
      )}
    </li>
  );
}
