'use client';

import Link from 'next/link';
import { DaftarKontrak } from '@/komponen/daftar-kontrak';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import { alamatPilihan } from '@/lib/denah';
import { pesanGalat } from '@/lib/klien';
import { menempati } from '@/lib/kontrak';
import { useDaftarKontrak } from '@/lib/kos';
import { useKos } from './kerangka';

/** Beranda penghuni: kontraknya sendiri dan letak kamarnya. */
export function KamarSaya() {
  const { id: organisasi } = useKos();
  const { data, error } = useDaftarKontrak(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat kamar Anda" />;
  if (data.length === 0) {
    return (
      <Kosong judul="Belum ada kamar">
        Akun Anda belum tersambung ke kamar. Minta undangan dari pemilik atau penjaga kos.
      </Kosong>
    );
  }
  return (
    <div className="grid gap-5">
      <DaftarKontrak organisasi={organisasi} kontrak={data} namaProperti={() => undefined} />
      {data
        .filter((k) => menempati(k.tahap))
        .map((k) => (
          <Link
            key={k.id}
            href={`/kos/${organisasi}/properti/${k.properti}/bangunan${alamatPilihan({ kamar: k.kamar })}`}
            className={`${kelasTombol()} justify-self-start`}
          >
            Lihat kamar {k.nomor} di bangunan 3D
          </Link>
        ))}
    </div>
  );
}
