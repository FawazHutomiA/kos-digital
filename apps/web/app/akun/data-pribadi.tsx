'use client';

import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { KolomKode } from '@/komponen/kolom-kode';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { hapusAkun } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom } from '@/lib/klien';
import { Butir, SandiSekarang, useDuaLangkah } from './keamanan';

export function DataPribadi() {
  const [hapus, setHapus] = useState(false);
  if (hapus) return <HapusAkun onTutup={() => setHapus(false)} />;
  return (
    <div className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
      <Butir
        judul="Salinan data saya"
        keterangan="Satu file berisi data akun, sewa, pembayaran, dan keluhan Anda di semua kos."
      >
        <a href="/api/v1/akun/salinan" download className={kelasTombol()}>
          Unduh data saya
        </a>
      </Butir>
      <Butir judul="Hapus akun" keterangan="Akun dan semua perangkatnya dihapus untuk selamanya.">
        <Tombol ragam="bahaya" onClick={() => setHapus(true)}>
          Hapus akun
        </Tombol>
      </Butir>
    </div>
  );
}

function HapusAkun({ onTutup }: { onTutup: () => void }) {
  const { data } = useDuaLangkah();
  const hapus = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const { kata_sandi, kode } = isian(f, 'kata_sandi', 'kode');
      return hapusAkun({ ...api, body: { kata_sandi, kode: kode || null } });
    },
    // Muat dari awal, supaya tidak ada data akun ini yang tertinggal di halaman.
    onSuccess: () => window.location.assign('/'),
  });
  return (
    <Formulir judul="Hapus akun" kirim={hapus} teks="Hapus akun selamanya" bahaya onTutup={onTutup}>
      <ul className="mb-4 list-disc space-y-1 pl-5">
        <li>Nama, email, dan nomor HP di akun ini dihapus, dan Anda tidak bisa masuk lagi.</li>
        <li>Pemilik kos menerima permintaan untuk menghapus data sewa Anda yang mereka simpan.</li>
        <li>Catatan pembayaran tetap ada di pembukuan kos, tanpa nama Anda setelah pemilik menghapusnya.</li>
        <li>Cadangan sistem masih memuat data lama paling lama 30 hari.</li>
      </ul>
      <SandiSekarang galat={hapus.error} />
      {data?.aktif && <KolomKode galat={galatKolom(hapus.error, 'kode')} />}
    </Formulir>
  );
}
