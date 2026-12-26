'use client';

import Link from 'next/link';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import type { Properti } from '@/lib/api';
import { pesanGalat } from '@/lib/klien';
import { useProperti } from '@/lib/kos';
import { useKos } from './kerangka';

const KARTU = 'block h-full rounded-xl border border-garis bg-kertas px-5 py-4';

export default function PropertiHalaman() {
  const kos = useKos();
  const { data, error } = useProperti(kos.id);
  const owner = kos.peran === 'owner';
  return (
    <>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat properti" />}
      {data?.length === 0 && (
        <Kosong judul="Belum ada properti">
          {owner
            ? 'Masukkan kos pertama Anda. Cukup isi jumlah lantai, jumlah kamar, ukuran, dan harganya.'
            : 'Owner belum menugaskan properti kepada Anda.'}
        </Kosong>
      )}
      {data && data.length > 0 && (
        <ul className="grid gap-3 sm:grid-cols-2">
          {data.map((p) => (
            <li key={p.id}>
              {kos.peran === 'penghuni' ? (
                <div className={KARTU}>
                  <p className="font-bold text-lg">{p.nama}</p>
                </div>
              ) : (
                <Link href={`/kos/${kos.id}/properti/${p.id}`} className={`${KARTU} hover:border-redam`}>
                  <p className="font-bold text-lg">{p.nama}</p>
                  <p className="text-redam">{ringkas(p)}</p>
                </Link>
              )}
            </li>
          ))}
        </ul>
      )}
      {owner && data && (
        <Link href={`/kos/${kos.id}/properti/baru`} className={`mt-6 ${kelasTombol('utama')}`}>
          Tambah properti
        </Link>
      )}
    </>
  );
}

const ringkas = (p: Properti) =>
  p.jumlah_kamar === 0 ? 'Belum ada kamar' : `${p.jumlah_lantai} lantai · ${p.jumlah_kamar} kamar`;
