'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import { Terlindung } from '@/komponen/terlindung';
import { Tombol } from '@/komponen/tombol';
import { akhiriSesi, daftarSesi, keluar } from '@/lib/api';
import { waktuWib } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { sudahKeluar } from '@/lib/saya';
import { DataPribadi } from './data-pribadi';
import { Keamanan } from './keamanan';
import { Pemberitahuan } from './pemberitahuan';

export function Akun() {
  const klien = useQueryClient();
  const kirim = useMutation({
    mutationFn: () => keluar(api),
    onSuccess: () => sudahKeluar(klien),
  });
  return (
    <Terlindung>
      {(saya) => (
        <>
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div>
              <h1 className="font-bold text-2xl">{saya.nama}</h1>
              <p className="mt-1 text-redam">{[saya.email, saya.nomor_hp].filter(Boolean).join(' · ')}</p>
            </div>
            <Tombol sibuk={kirim.isPending} onClick={() => kirim.mutate()}>
              Keluar
            </Tombol>
          </div>
          {kirim.error && <PesanGalat>{pesanGalat(kirim.error)}</PesanGalat>}
          <h2 className="mt-8 mb-3 font-bold text-lg">Akun dan keamanan</h2>
          <Keamanan saya={saya} />
          <h2 className="mt-8 mb-3 font-bold text-lg">Pemberitahuan</h2>
          <Pemberitahuan saya={saya} />
          <h2 className="mt-8 mb-3 font-bold text-lg">Perangkat yang sedang masuk</h2>
          <DaftarSesi />
          <h2 className="mt-8 mb-3 font-bold text-lg">Data pribadi</h2>
          <DataPribadi />
        </>
      )}
    </Terlindung>
  );
}

function DaftarSesi() {
  const klien = useQueryClient();
  const { data, error } = useQuery({
    queryKey: ['sesi'],
    queryFn: async ({ signal }) => (await daftarSesi({ ...api, signal })).data,
  });
  const akhiri = useMutation({
    mutationFn: (sesi: string) => akhiriSesi({ ...api, path: { sesi } }),
    onSettled: () => klien.invalidateQueries({ queryKey: ['sesi'] }),
  });
  const galat = error ?? akhiri.error;
  return (
    <div className="grid gap-3">
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat perangkat" />}
      {data && (
        <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
          {data.map((s) => (
            <li key={s.id} className="flex flex-wrap items-center justify-between gap-3 py-4">
              <div>
                <p className="font-semibold">{s.perangkat}</p>
                <p className="text-redam">
                  {s.ini ? 'Perangkat ini' : `Terakhir dipakai ${waktuWib(s.terakhir_dipakai)}`}
                </p>
              </div>
              {!s.ini && (
                <Tombol
                  aria-label={`Keluarkan ${s.perangkat}`}
                  sibuk={akhiri.isPending && akhiri.variables === s.id}
                  onClick={() => akhiri.mutate(s.id)}
                >
                  Keluarkan
                </Tombol>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
