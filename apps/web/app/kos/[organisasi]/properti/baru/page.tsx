'use client';

import { useMutation } from '@tanstack/react-query';
import { useRouter } from 'next/navigation';
import { useState } from 'react';
import { bacaTipe, IsianTipe } from '@/komponen/isian-tipe';
import { Kolom } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { PilihZona } from '@/komponen/pilih-zona';
import { Tombol } from '@/komponen/tombol';
import { buatProperti, type ZonaWaktu } from '@/lib/api';
import { bacaBulat } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../kerangka';

const SUSUNAN_AWAL = { jumlah_lantai: 1, kamar_per_lantai: 4 };

const susunan = (f: HTMLFormElement) => {
  const { lantai, kamar } = isian(f, 'lantai', 'kamar');
  return { jumlah_lantai: bacaBulat(lantai), kamar_per_lantai: bacaBulat(kamar) };
};

/** Panduan awal. Satu halaman saja, supaya semua isian bisa diperiksa sekaligus sebelum dikirim. */
export default function PropertiBaru() {
  const { id: organisasi } = useKos();
  const router = useRouter();
  const segarkan = useSegarkan(organisasi);
  const [susun, setSusun] = useState(SUSUNAN_AWAL);
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => {
      const { nama, zona } = isian(f, 'nama', 'zona');
      const body = { nama, zona_waktu: zona as ZonaWaktu, ...susunan(f), ...bacaTipe(f) };
      return (await buatProperti({ ...api, path: { organisasi }, body })).data;
    },
    onSuccess: ({ id }, f) => {
      // Next.js menyimpan halaman yang ditinggalkan, jadi isian lama akan muncul lagi bila tidak dikosongkan.
      f.reset();
      setSusun(SUSUNAN_AWAL);
      segarkan();
      router.replace(`/kos/${organisasi}/properti/${id}`);
    },
  });
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      className="max-w-lg"
      onInput={(e) => setSusun(susunan(e.currentTarget))}
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h2 className="font-bold text-xl">Tambah properti</h2>
      <p className="mt-1 mb-6 text-redam">
        Isi keadaan umumnya dulu. Kamar yang berbeda bisa diubah satu per satu nanti.
      </p>

      <h3 className="mb-3 font-bold text-lg">Bangunan</h3>
      <Kolom label="Nama properti" name="nama" bantuan="Contoh: Kos Melati" galat={galatKolom(kirim.error, 'nama')} />
      <PilihZona />
      <div className="grid grid-cols-2 gap-x-4">
        <Kolom
          label="Jumlah lantai"
          name="lantai"
          inputMode="numeric"
          autoComplete="off"
          defaultValue={SUSUNAN_AWAL.jumlah_lantai}
          bantuan="Paling banyak 6"
          galat={galatKolom(kirim.error, 'jumlah_lantai')}
        />
        <Kolom
          label="Kamar per lantai"
          name="kamar"
          inputMode="numeric"
          autoComplete="off"
          defaultValue={SUSUNAN_AWAL.kamar_per_lantai}
          bantuan="Isi 0 bila kamarnya akan diimpor dari file"
          galat={galatKolom(kirim.error, 'kamar_per_lantai')}
        />
      </div>
      <p role="status" className="mb-6 rounded-lg bg-aksen-muda px-4 py-3 empty:hidden">
        {pratinjau(susun.jumlah_lantai, susun.kamar_per_lantai)}
      </p>

      <h3 className="mb-3 font-bold text-lg">Kamar</h3>
      <IsianTipe galat={kirim.error} />

      <div className="mt-6 grid gap-4">
        {umum && <PesanGalat>{umum}</PesanGalat>}
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending} className="justify-self-start">
          Buat properti
        </Tombol>
      </div>
    </form>
  );
}

/** Nomor mengikuti lantainya, sama seperti yang dibuat API: 101, 102, 201, dan seterusnya. */
function pratinjau(lantai: number, perLantai: number) {
  if (lantai < 1 || lantai > 6 || perLantai < 0 || perLantai > 30) return null;
  if (perLantai === 0) return 'Properti dibuat tanpa kamar. Setelah ini kamarnya bisa diimpor dari file.';
  const jumlah = lantai * perLantai;
  if (jumlah > 100) return `${jumlah} kamar. Satu properti paling banyak 100 kamar.`;
  if (jumlah === 1) return 'Akan dibuat 1 kamar, bernomor 101.';
  return `Akan dibuat ${jumlah} kamar, bernomor 101 sampai ${lantai * 100 + perLantai}.`;
}
