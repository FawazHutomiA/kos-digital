'use client';

import Link from 'next/link';
import { Memuat } from '@/komponen/halaman-kecil';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import type { Keluhan, StatusKeluhan } from '@/lib/api';
import { NAMA_BARANG, rupiah } from '@/lib/bangunan';
import { pesanGalat } from '@/lib/klien';
import { useDaftarKeluhan, useSaranGanti } from '@/lib/kos';
import { useKos } from '../kerangka';
import { DaftarKeluhan } from './daftar';

const KELOMPOK: [StatusKeluhan, string][] = [
  ['baru', 'Belum dikerjakan'],
  ['dikerjakan', 'Sedang dikerjakan'],
  ['menunggu_konfirmasi', 'Menunggu konfirmasi pelapor'],
  ['selesai', 'Terakhir selesai'],
];

export default function KeluhanHalaman() {
  const { id: organisasi, peran } = useKos();
  const { data, error } = useDaftarKeluhan(organisasi);
  return (
    <div className="grid gap-8">
      <Link href={`/kos/${organisasi}/keluhan/baru`} className={`${kelasTombol('utama')} justify-self-start`}>
        Laporkan masalah
      </Link>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat keluhan" />}
      {data?.keluhan.length === 0 && (
        <Kosong judul="Belum ada keluhan">
          {peran === 'penghuni'
            ? 'Laporkan bila ada yang rusak di kamar Anda atau di area bersama.'
            : 'Laporan dari penghuni dan penjaga muncul di sini.'}
        </Kosong>
      )}
      {data &&
        KELOMPOK.map(([status, judul]) => (
          <Kelompok key={status} judul={judul} keluhan={data.keluhan.filter((k) => k.status === status)} />
        ))}
      {peran !== 'penghuni' && <SaranGanti />}
    </div>
  );
}

function Kelompok({ judul, keluhan }: { judul: string; keluhan: Keluhan[] }) {
  const { id: organisasi } = useKos();
  if (keluhan.length === 0) return null;
  return (
    <section aria-label={judul}>
      <h2 className="mb-3 font-bold text-lg">
        {judul} ({keluhan.length})
      </h2>
      <DaftarKeluhan organisasi={organisasi} keluhan={keluhan} />
    </section>
  );
}

function SaranGanti() {
  const { id: organisasi } = useKos();
  const { data, error } = useSaranGanti(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data || data.length === 0) return null;
  return (
    <section aria-label="Sebaiknya diganti">
      <h2 className="mb-1 font-bold text-lg">Sebaiknya diganti ({data.length})</h2>
      <p className="mb-3 text-redam">
        Diservis 3 kali atau lebih dalam setahun, dan biayanya sudah lewat 35% harga barang baru.
      </p>
      <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
        {data.map((s) => (
          <li key={s.barang}>
            <Link
              href={`/kos/${organisasi}/properti/${s.properti}/kamar/${s.kamar}`}
              className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-5 py-4 hover:bg-latar"
            >
              <span className="min-w-0">
                <span className="block font-semibold">
                  {NAMA_BARANG[s.jenis]} kamar {s.nomor}
                </span>
                <span className="block text-redam">{s.nama_properti}</span>
                <span className="block">
                  {s.kali_setahun} kali servis, {rupiah(s.biaya_setahun)}. Harga baru {rupiah(s.harga_baru)}.
                </span>
              </span>
              <Lencana ragam="ganti" />
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}
