'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Terlindung } from '@/komponen/terlindung';
import { Tombol } from '@/komponen/tombol';
import { buatOrganisasi, type Saya } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { KUNCI_SAYA, NAMA_PERAN } from '@/lib/saya';

export function PilihKos() {
  return <Terlindung>{(saya) => <Isi saya={saya} />}</Terlindung>;
}

function Isi({ saya }: { saya: Saya }) {
  const router = useRouter();
  const satu = saya.organisasi.length === 1 ? saya.organisasi[0]?.id : undefined;
  useEffect(() => {
    if (satu) router.replace(`/kos/${satu}`);
  }, [satu, router]);
  if (satu) return <Memuat teks="Membuka kos" />;
  return (
    <>
      <h1 className="mb-5 font-bold text-2xl">Kos saya</h1>
      {saya.organisasi.length === 0 ? (
        <Kosong judul="Belum ada kos">
          Buka tautan undangan dari pengelola kos Anda, atau buat usaha kos sendiri di bawah.
        </Kosong>
      ) : (
        <ul className="grid gap-3 sm:grid-cols-2">
          {saya.organisasi.map((o) => (
            <li key={o.id}>
              <Link
                href={`/kos/${o.id}`}
                className="block rounded-xl border border-garis bg-kertas px-5 py-4 hover:border-aksen"
              >
                <span className="font-bold text-lg">{o.nama}</span>
                <span className="block text-redam">
                  {o.bantuan ? 'Akses bantuan, hanya melihat' : NAMA_PERAN[o.peran]}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
      <KosBaru />
    </>
  );
}

function KosBaru() {
  const router = useRouter();
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => (await buatOrganisasi({ ...api, body: isian(f, 'nama') })).data,
    onSuccess: async ({ id }) => {
      await klien.invalidateQueries({ queryKey: KUNCI_SAYA });
      router.push(`/kos/${id}`);
    },
  });
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      className="mt-8 max-w-sm"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h2 className="mb-2 font-bold text-lg">Buat usaha kos baru</h2>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom label="Nama usaha kos" name="nama" galat={galatKolom(kirim.error, 'nama')} />
      <Tombol type="submit" sibuk={kirim.isPending} className="mt-2">
        Buat
      </Tombol>
    </form>
  );
}
