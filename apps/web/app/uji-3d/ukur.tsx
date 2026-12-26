'use client';

import dynamic from 'next/dynamic';
import { useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { Tombol } from '@/komponen/tombol';
import { type Pilihan, susunDenah } from '@/lib/denah';
import type { Hasil } from './putaran';

const KanvasUkur = dynamic(() => import('./putaran'), {
  ssr: false,
  loading: () => <Memuat teks="Menyiapkan tampilan 3D" />,
});

const TIPE = [
  { id: 'a', nama: 'A', lebar_cm: 300, panjang_cm: 400 },
  { id: 'b', nama: 'B', lebar_cm: 350, panjang_cm: 500 },
].map((t) => ({
  ...t,
  harga: null,
  barang: ['ac', 'kipas', 'kasur', 'lemari', 'meja', 'kamar_mandi', 'lampu'] as const,
}));

/** Batas terbesar yang diizinkan API: 100 kamar di 6 lantai, semuanya berisi lengkap. */
const DENAH = susunDenah({
  nama: 'Contoh 100 kamar',
  jumlah_lantai: 6,
  tipe: TIPE.map((t) => ({ ...t, barang: [...t.barang] })),
  kamar: Array.from({ length: 100 }, (_, i) => {
    const nomor = `${(i % 6) + 1}${String(Math.floor(i / 6) + 1).padStart(2, '0')}`;
    return {
      id: nomor,
      tipe: i % 5 ? 'a' : 'b',
      nomor,
      lantai: (i % 6) + 1,
      harga: null,
      diarsipkan: false,
      hunian: i % 4 ? ('terisi' as const) : ('kosong' as const),
      kontrak: null,
      penghuni: null,
      pembayaran: null,
      keluhan: 0,
    };
  }),
});

export function Ukur() {
  const [pilihan, setPilihan] = useState<Pilihan>({});
  const [jalan, setJalan] = useState(false);
  const [ulang, setUlang] = useState(0);
  const [hasil, setHasil] = useState<Hasil | 'gagal' | null>(null);
  return (
    <>
      {/* Dikunci selama mengukur. Satu ketukan bisa membuka satu kamar, lalu hasilnya bukan lagi untuk 100 kamar. */}
      <div
        inert={jalan}
        className="h-[min(62svh,36rem)] min-h-80 overflow-hidden rounded-xl border border-garis bg-[#dfe5ea]"
      >
        <KanvasUkur
          denah={DENAH}
          pilihan={pilihan}
          jalan={jalan}
          ulang={ulang}
          onPilih={setPilihan}
          onGagal={() => setHasil('gagal')}
          onHasil={(h) => {
            setHasil(h);
            setJalan(false);
          }}
        />
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-3">
        <Tombol
          ragam="utama"
          sibuk={jalan}
          onClick={() => {
            setPilihan({});
            setUlang((n) => n + 1);
            setHasil(null);
            setJalan(true);
          }}
        >
          Mulai ukur
        </Tombol>
        <Tombol disabled={jalan} onClick={() => setPilihan({})}>
          Lihat semua
        </Tombol>
      </div>
      <div role="status" className="mt-4">
        {hasil === 'gagal' && 'Tampilan 3D berhenti di perangkat ini.'}
        {hasil && hasil !== 'gagal' && (
          <>
            <p className="font-bold text-lg">
              {hasil.fps} gambar per detik ({hasil.fps >= 30 ? 'lancar' : 'di bawah batas 30'})
            </p>
            <p className="text-redam">
              Gambar terlambat {hasil.terlambat}%, {hasil.perintah} perintah gambar,{' '}
              {hasil.segitiga.toLocaleString('id-ID')} segitiga, mode {hasil.hemat ? 'hemat' : 'penuh'}.
            </p>
          </>
        )}
      </div>
    </>
  );
}
