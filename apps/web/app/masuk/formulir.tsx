'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useRouter, useSearchParams } from 'next/navigation';
import { Kolom } from '@/komponen/kolom';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { masuk } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, pesanGalat, tujuanAman } from '@/lib/klien';
import { sudahMasuk } from '@/lib/saya';

export function FormulirMasuk() {
  const router = useRouter();
  const klien = useQueryClient();
  const ke = tujuanAman(useSearchParams().get('ke'));
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => masuk({ ...api, body: isian(f, 'identitas', 'kata_sandi') }),
    onSuccess: () => {
      sudahMasuk(klien);
      router.replace(ke);
    },
  });
  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {kirim.error && <PesanGalat>{pesanGalat(kirim.error)}</PesanGalat>}
      <Kolom
        label="Email atau nomor HP"
        name="identitas"
        autoComplete="username"
        autoCapitalize="none"
        className="mt-3"
      />
      <KolomSandi label="Kata sandi" name="kata_sandi" autoComplete="current-password" />
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending || kirim.isSuccess} className="mt-2 w-full">
        Masuk
      </Tombol>
      <p className="mt-4 flex flex-wrap justify-between gap-2">
        <Link href="/lupa-sandi" className="font-semibold text-aksen underline">
          Lupa kata sandi
        </Link>
        <Link href="/daftar" className="font-semibold text-aksen underline">
          Daftar sebagai owner
        </Link>
      </p>
    </form>
  );
}
