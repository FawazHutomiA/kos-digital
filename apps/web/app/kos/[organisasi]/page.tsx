'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { buatProperti } from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum, pesanGalat } from '@/lib/klien';
import { kunciProperti, useProperti } from '@/lib/kos';
import { useKos } from './kerangka';

export default function PropertiHalaman() {
  const kos = useKos();
  const { data, error } = useProperti(kos.id);
  return (
    <>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat properti" />}
      {data?.length === 0 && (
        <Kosong judul="Belum ada properti">
          {kos.peran === 'owner'
            ? 'Tambahkan lokasi kos pertama Anda di bawah.'
            : 'Owner belum menugaskan properti kepada Anda.'}
        </Kosong>
      )}
      {data && data.length > 0 && (
        <ul className="grid gap-3 sm:grid-cols-2">
          {data.map((p) => (
            <li key={p.id} className="rounded-xl border border-garis bg-kertas px-5 py-4 font-bold text-lg">
              {p.nama}
            </li>
          ))}
        </ul>
      )}
      {kos.peran === 'owner' && <PropertiBaru organisasi={kos.id} />}
    </>
  );
}

function PropertiBaru({ organisasi }: { organisasi: string }) {
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => buatProperti({ ...api, path: { organisasi }, body: isian(f, 'nama') }),
    onSuccess: (_, f) => {
      f.reset();
      return klien.invalidateQueries({ queryKey: kunciProperti(organisasi) });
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
      <h2 className="mb-2 font-bold text-lg">Tambah properti</h2>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom label="Nama properti" name="nama" bantuan="Contoh: Kos Melati" galat={galatKolom(kirim.error, 'nama')} />
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending} className="mt-2">
        Tambah
      </Tombol>
    </form>
  );
}
