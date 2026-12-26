'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { gabung, keluar, periksaUndangan, terimaUndangan } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum, pesanGalat } from '@/lib/klien';
import { NAMA_PERAN, sudahKeluar, sudahMasuk, useSaya } from '@/lib/saya';
import { lupakanToken, useToken } from '@/lib/token';

export function TerimaUndangan() {
  const token = useToken('undangan');
  const saya = useSaya();
  const router = useRouter();
  const klien = useQueryClient();
  const [selesai, setSelesai] = useState(false);
  const berhasil = () => {
    setSelesai(true);
    lupakanToken('undangan');
    sudahMasuk(klien);
    router.replace('/kos');
  };
  const undangan = useQuery({
    queryKey: ['undangan', token],
    queryFn: async ({ signal }) => (await periksaUndangan({ ...api, signal, body: { token: token ?? '' } })).data,
    enabled: Boolean(token),
    staleTime: Number.POSITIVE_INFINITY,
  });

  if (selesai) return <Memuat teks="Membuka kos" />;
  if (token === null) return <PesanGalat>Tautannya tidak lengkap. Buka lagi tautan yang Anda terima.</PesanGalat>;
  if (undangan.error) return <PesanGalat>{pesanGalat(undangan.error)}</PesanGalat>;
  if (!token || !undangan.data || saya.isPending) return <Memuat teks="Memeriksa undangan" />;
  return (
    <>
      <p className="mb-4 text-lg">
        Anda diundang ke <strong>{undangan.data.organisasi}</strong> sebagai{' '}
        <strong>{NAMA_PERAN[undangan.data.peran].toLowerCase()}</strong>.
      </p>
      {saya.data ? (
        <PakaiAkunIni token={token} nama={saya.data.nama} onBerhasil={berhasil} />
      ) : (
        <AkunBaru token={token} onBerhasil={berhasil} />
      )}
    </>
  );
}

function PakaiAkunIni({ token, nama, onBerhasil }: { token: string; nama: string; onBerhasil: () => void }) {
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: () => gabung({ ...api, body: { token } }),
    onSuccess: onBerhasil,
  });
  const ganti = useMutation({
    mutationFn: () => keluar(api),
    onSuccess: () => sudahKeluar(klien),
  });
  const galat = kirim.error ?? ganti.error;
  return (
    <>
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      <Tombol
        ragam="utama"
        sibuk={kirim.isPending || kirim.isSuccess}
        onClick={() => kirim.mutate()}
        className="mt-3 w-full"
      >
        Bergabung sebagai {nama}
      </Tombol>
      <Tombol sibuk={ganti.isPending} onClick={() => ganti.mutate()} className="mt-3 w-full">
        Ini bukan akun saya
      </Tombol>
    </>
  );
}

function AkunBaru({ token, onBerhasil }: { token: string; onBerhasil: () => void }) {
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) =>
      terimaUndangan({ ...api, body: { token, ...isian(f, 'nama', 'identitas', 'kata_sandi') } }),
    onSuccess: onBerhasil,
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
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom label="Nama Anda" name="nama" autoComplete="name" galat={galat('nama')} className="mt-3" />
      <Kolom
        label="Nomor HP"
        name="identitas"
        autoComplete="username"
        autoCapitalize="none"
        bantuan="Dipakai untuk masuk. Email juga boleh."
        galat={galat('identitas')}
      />
      <KolomSandi
        label="Buat kata sandi"
        name="kata_sandi"
        autoComplete="new-password"
        bantuan="Paling sedikit 10 huruf."
        galat={galat('kata_sandi')}
      />
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending || kirim.isSuccess} className="mt-2 w-full">
        Buat akun dan bergabung
      </Tombol>
      <p className="mt-4">
        Sudah punya akun?{' '}
        <Link href="/masuk?ke=/undangan" className="font-semibold text-aksen underline">
          Masuk dulu
        </Link>
      </p>
    </form>
  );
}
