'use client';

import { useMutation, useQuery } from '@tanstack/react-query';
import { Formulir } from '@/komponen/formulir';
import { Pilihan } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { bukaBantuan, hentikanBantuan, izinkanBantuan } from '@/lib/api';
import { waktuSingkat } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useSegarkan, useUbah } from '@/lib/kos';
import { yangDibuka } from '@/lib/paket';
import { useKos } from '../kerangka';

/** Izin sementara untuk tim Tom Kos, beserta catatan semua yang mereka buka. */
export function Bantuan() {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi };
  const { data, error } = useQuery({
    queryKey: ['kos', organisasi, 'bantuan'],
    queryFn: async ({ signal }) => (await bukaBantuan({ ...api, signal, path })).data,
  });
  const beri = useUbah(
    organisasi,
    (f) => izinkanBantuan({ ...api, path, body: { jam: Number(isian(f, 'jam').jam) } }),
    () => {},
  );
  const henti = useMutation({ mutationFn: () => hentikanBantuan({ ...api, path }), onSuccess: segarkan });
  const galat = error ?? henti.error;
  return (
    <section aria-label="Akses bantuan" className="grid gap-3">
      <h2 className="font-bold text-xl">Akses bantuan</h2>
      <p className="max-w-2xl">
        Tim Tom Kos tidak bisa membuka data kos Anda. Bila butuh bantuan, izinkan mereka melihat untuk sementara. Mereka
        tidak bisa mengubah atau mengunduh apa pun, dan semua yang dibuka tercatat di sini.
      </p>
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      {data?.sampai && (
        <div className="flex flex-wrap items-center gap-4 rounded-xl border border-aksen bg-kertas p-5">
          <p className="min-w-0 flex-1 basis-60 font-semibold">Diizinkan sampai {waktuSingkat(data.sampai)}</p>
          <Tombol ragam="bahaya" sibuk={henti.isPending} onClick={() => henti.mutate()}>
            Hentikan sekarang
          </Tombol>
        </div>
      )}
      {data && !data.sampai && (
        <Formulir judul="Izinkan tim Tom Kos melihat" kirim={beri} teks="Izinkan">
          <Pilihan label="Selama" name="jam" galat={galatKolom(beri.error, 'jam')} className="max-w-xs">
            <option value="1">1 jam</option>
            <option value="24">1 hari</option>
            <option value="72">3 hari</option>
          </Pilihan>
        </Formulir>
      )}
      {data && data.akses.length > 0 && (
        <ol
          aria-label="Yang dibuka tim Tom Kos"
          className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5"
        >
          {data.akses.map((a) => (
            <li key={a.id} className="py-3">
              <p>
                <strong>{a.admin}</strong> {yangDibuka(a.rute)}
              </p>
              <time dateTime={a.waktu} className="text-redam">
                {waktuSingkat(a.waktu)}
              </time>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
