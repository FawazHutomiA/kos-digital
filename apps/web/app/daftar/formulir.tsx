'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Kolom } from '@/komponen/kolom';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { daftar } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { sudahMasuk } from '@/lib/saya';

export function FormulirDaftar() {
  const router = useRouter();
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => daftar({ ...api, body: isian(f, 'nama', 'email', 'kata_sandi', 'organisasi') }),
    onSuccess: () => {
      sudahMasuk(klien);
      router.replace('/kos');
    },
  });
  const umum = galatUmum(kirim.error);
  const galat = (kolom: string) => galatKolom(kirim.error, kolom);
  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <p>Coba semua isi paket Pro selama 30 hari. Tidak perlu kartu atau transfer.</p>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom label="Nama Anda" name="nama" autoComplete="name" galat={galat('nama')} className="mt-3" />
      <Kolom
        label="Nama usaha kos"
        name="organisasi"
        bantuan="Satu usaha bisa punya beberapa lokasi kos."
        galat={galat('organisasi')}
      />
      <Kolom label="Email" name="email" type="email" autoComplete="email" galat={galat('email')} />
      <KolomSandi
        label="Kata sandi"
        name="kata_sandi"
        autoComplete="new-password"
        bantuan="Paling sedikit 10 huruf. Gabungan beberapa kata lebih mudah diingat."
        galat={galat('kata_sandi')}
      />
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending || kirim.isSuccess} className="mt-2 w-full">
        Buat akun
      </Tombol>
      <p className="mt-4">
        Sudah punya akun?{' '}
        <Link href="/masuk" className="font-semibold text-aksen underline">
          Masuk
        </Link>
      </p>
    </form>
  );
}
