'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { sandiBaru } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { sudahKeluar } from '@/lib/saya';
import { lupakanToken, useToken } from '@/lib/token';

export function FormulirSandiBaru() {
  const token = useToken('tautan-sandi');
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => sandiBaru({ ...api, body: { token: token ?? '', ...isian(f, 'kata_sandi') } }),
    onSuccess: () => {
      lupakanToken('tautan-sandi');
      sudahKeluar(klien);
    },
  });
  if (kirim.isSuccess) {
    return (
      <div role="status">
        <p>Kata sandi sudah diganti, dan semua perangkat yang masih masuk sudah dikeluarkan.</p>
        <Link href="/masuk" className={`${kelasTombol('utama')} mt-5 w-full`}>
          Masuk
        </Link>
      </div>
    );
  }
  if (token === null) return <PesanGalat>Tautannya tidak lengkap. Buka lagi tautan yang Anda terima.</PesanGalat>;
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <KolomSandi
        label="Kata sandi baru"
        name="kata_sandi"
        autoComplete="new-password"
        bantuan="Paling sedikit 10 huruf."
        galat={galatKolom(kirim.error, 'kata_sandi')}
        className="mt-3"
      />
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending} disabled={!token} className="mt-2 w-full">
        Simpan kata sandi
      </Tombol>
    </form>
  );
}
