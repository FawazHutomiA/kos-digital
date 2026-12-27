'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useRouter, useSearchParams } from 'next/navigation';
import { useState } from 'react';
import { Kolom } from '@/komponen/kolom';
import { KolomKode } from '@/komponen/kolom-kode';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { masuk } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum, kodeGalat, tujuanAman } from '@/lib/klien';
import { sudahMasuk } from '@/lib/saya';

export function FormulirMasuk() {
  const router = useRouter();
  const klien = useQueryClient();
  const ke = tujuanAman(useSearchParams().get('ke'));
  const [perluKode, setPerluKode] = useState(false);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const { kode, ...akun } = isian(f, 'identitas', 'kata_sandi', 'kode');
      return masuk({ ...api, body: { ...akun, kode: kode || null } });
    },
    onSuccess: () => {
      sudahMasuk(klien);
      router.replace(ke);
    },
    onError: (galat) => {
      if (kodeGalat(galat) === 'kode_diperlukan') setPerluKode(true);
    },
  });
  // Permintaan kode yang pertama adalah langkah berikutnya, bukan kegagalan.
  const umum = kodeGalat(kirim.error) === 'kode_diperlukan' ? undefined : galatUmum(kirim.error);
  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      {/* Tetap di halaman, karena dikirim lagi bersama kodenya. */}
      <div hidden={perluKode}>
        <Kolom
          label="Email atau nomor HP"
          name="identitas"
          autoComplete="username"
          autoCapitalize="none"
          className="mt-3"
        />
        <KolomSandi label="Kata sandi" name="kata_sandi" autoComplete="current-password" />
      </div>
      {perluKode && <KolomKode galat={galatKolom(kirim.error, 'kode')} fokus />}
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending || kirim.isSuccess} className="mt-2 w-full">
        Masuk
      </Tombol>
      {perluKode ? (
        <Tombol
          className="mt-3 w-full"
          onClick={() => {
            setPerluKode(false);
            kirim.reset();
          }}
        >
          Kembali
        </Tombol>
      ) : (
        <p className="mt-4 flex flex-wrap justify-between gap-2">
          <Link href="/lupa-sandi" className="font-semibold text-aksen underline">
            Lupa kata sandi
          </Link>
          <Link href="/daftar" className="font-semibold text-aksen underline">
            Daftar sebagai owner
          </Link>
        </p>
      )}
    </form>
  );
}
