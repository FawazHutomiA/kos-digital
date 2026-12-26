'use client';

import Link from 'next/link';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import type { Properti } from '@/lib/api';
import { pesanGalat } from '@/lib/klien';
import { useDaftarKeluhan, useProperti } from '@/lib/kos';
import { KamarSaya } from './kamar-saya';
import { DaftarKeluhan, perluDikerjakan } from './keluhan/daftar';
import { useKos } from './kerangka';

export default function Beranda() {
  const { peran } = useKos();
  if (peran === 'penghuni') return <KamarSaya />;
  if (peran === 'owner') return <DaftarProperti />;
  return (
    <div className="grid gap-8">
      <Tugas />
      <section aria-label="Properti">
        <h2 className="mb-3 font-bold text-lg">Properti</h2>
        <DaftarProperti />
      </section>
    </div>
  );
}

/** Penjaga mulai dari pekerjaan yang menunggunya. */
function Tugas() {
  const { id: organisasi } = useKos();
  const { data, error } = useDaftarKeluhan(organisasi);
  const tugas = data?.keluhan.filter(perluDikerjakan) ?? [];
  return (
    <section aria-label="Tugas">
      <h2 className="mb-3 font-bold text-lg">Tugas{tugas.length > 0 && ` (${tugas.length})`}</h2>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat tugas" />}
      {data && tugas.length === 0 && <p className="text-redam">Tidak ada keluhan yang perlu dikerjakan.</p>}
      {tugas.length > 0 && <DaftarKeluhan organisasi={organisasi} keluhan={tugas} />}
    </section>
  );
}

function DaftarProperti() {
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
              <Link
                href={`/kos/${kos.id}/properti/${p.id}`}
                className="block h-full rounded-xl border border-garis bg-kertas px-5 py-4 hover:border-redam"
              >
                <p className="font-bold text-lg">{p.nama}</p>
                <p className="text-redam">{ringkas(p)}</p>
              </Link>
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
