'use client';

import Link from 'next/link';
import { Memuat } from '@/komponen/halaman-kecil';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import type { RingkasTagihan } from '@/lib/api';
import { rupiah } from '@/lib/bangunan';
import { pesanGalat } from '@/lib/klien';
import { useDaftarPembayaran, useDaftarTagihan, useProperti } from '@/lib/kos';
import { useKos } from '../kerangka';
import { BukuTagihan } from './buku';
import { HasilBayar } from './hasil';
import { keterangan } from './keterangan';
import { DaftarPembayaran } from './pembayaran';

export default function TagihanHalaman() {
  const { id: organisasi, peran } = useKos();
  const { data, error } = useDaftarTagihan(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat tagihan" />;
  if (peran === 'penghuni') return <Milikku tagihan={data} />;
  return (
    <div className="grid gap-6">
      {peran === 'owner' && (
        <p>
          <Link
            href={`/kos/${organisasi}/pembayaran-online`}
            className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
          >
            Atur pembayaran online
          </Link>
        </p>
      )}
      <Semua tagihan={data} />
    </div>
  );
}

function Milikku({ tagihan }: { tagihan: RingkasTagihan[] }) {
  if (tagihan.length === 0) {
    return <Kosong judul="Belum ada tagihan">Tagihan muncul di sini setelah Anda tercatat menempati kamar.</Kosong>;
  }
  return (
    <div className="grid gap-10">
      <HasilBayar />
      {tagihan.map((t) => (
        <div key={t.kontrak}>
          <h2 className="mb-3 font-bold text-xl">Kamar {t.nomor}</h2>
          <BukuTagihan kontrak={t.kontrak} nama={`kamar ${t.nomor}`} />
        </div>
      ))}
    </div>
  );
}

function Semua({ tagihan }: { tagihan: RingkasTagihan[] }) {
  const { id: organisasi, peran } = useKos();
  const { data: pembayaran, error } = useDaftarPembayaran(organisasi);
  const menunggu = pembayaran?.filter((p) => p.status === 'menunggu') ?? [];
  const selesai = pembayaran?.filter((p) => p.status !== 'menunggu') ?? [];
  const tinggal = tagihan.filter((t) => !t.sudah_keluar);
  const tunggakan = tagihan.reduce((n, t) => n + (t.tunggakan ?? 0), 0);
  if (tagihan.length === 0 && pembayaran?.length === 0) {
    return <Kosong judul="Belum ada tagihan">Tagihan terbit sendiri setelah penghuni dimasukkan ke kamar.</Kosong>;
  }
  return (
    <div className="grid gap-8">
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {tunggakan > 0 && (
        <p>
          Seluruh tunggakan <strong>{rupiah(tunggakan)}</strong>
        </p>
      )}
      {menunggu.length > 0 && (
        <Bagian judul={`Menunggu pengesahan (${menunggu.length})`}>
          {peran === 'penjaga' && <p className="mb-3 text-redam">Hanya owner yang bisa mengesahkan pembayaran.</p>}
          <DaftarPembayaran pembayaran={menunggu} kamar />
        </Bagian>
      )}
      <Kelompok judul="Menunggak" tagihan={tinggal.filter((t) => t.status === 'menunggak')} />
      <Kelompok judul="Segera jatuh tempo" tagihan={tinggal.filter((t) => t.status === 'segera')} />
      <Kelompok judul="Sudah keluar, belum selesai" tagihan={tagihan.filter((t) => t.sudah_keluar)} />
      <Kelompok judul="Lunas" tagihan={tinggal.filter((t) => t.status === 'lunas')} />
      {selesai.length > 0 && (
        <Bagian judul="Pembayaran terakhir">
          <DaftarPembayaran pembayaran={selesai} kamar />
        </Bagian>
      )}
    </div>
  );
}

function Bagian({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <section aria-label={judul.replace(/ \(\d+\)$/, '')}>
      <h2 className="mb-3 font-bold text-lg">{judul}</h2>
      {children}
    </section>
  );
}

function Kelompok({ judul, tagihan }: { judul: string; tagihan: RingkasTagihan[] }) {
  const { id: organisasi } = useKos();
  const properti = useProperti(organisasi);
  if (tagihan.length === 0) return null;
  return (
    <Bagian judul={`${judul} (${tagihan.length})`}>
      <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
        {tagihan.map((t) => {
          const nama = properti.data?.find((p) => p.id === t.properti)?.nama;
          return (
            <li key={t.kontrak}>
              <Link
                href={`/kos/${organisasi}/penghuni/${t.kontrak}`}
                className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-5 py-4 hover:bg-latar"
              >
                <span className="min-w-0">
                  <span className="block break-words font-semibold">{t.nama}</span>
                  <span className="block text-redam">
                    Kamar {t.nomor}
                    {nama && ` · ${nama}`}
                  </span>
                  <span className="block">{keterangan(t)}</span>
                </span>
                <Lencana ragam={t.status} />
              </Link>
            </li>
          );
        })}
      </ul>
    </Bagian>
  );
}
