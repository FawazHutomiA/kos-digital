'use client';

import { useQuery } from '@tanstack/react-query';
import { Lencana, type RagamLencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { type KondisiLayanan, type NamaLayanan, type Status, status } from '@/lib/api';
import { waktuWib } from '@/lib/format';
import { klienBrowser, pesanGalat } from '@/lib/klien';

const NAMA: Record<NamaLayanan, string> = {
  jadwal_harian: 'Jadwal harian',
  cadangan_harian: 'Cadangan harian',
  pengingat: 'Pengingat dan kabar',
};

const KONDISI: Record<KondisiLayanan, { teks: string; ragam: RagamLencana }> = {
  berjalan: { teks: 'Berjalan', ragam: 'lunas' },
  berhenti: { teks: 'Terlewat', ragam: 'menunggak' },
  belum_pernah: { teks: 'Belum pernah berjalan', ragam: 'kosong' },
};

export function StatusSistem({ awal, galatAwal }: { awal?: Status; galatAwal?: string }) {
  const { data, error, isFetching, isFetched, refetch } = useQuery({
    queryKey: ['status'],
    queryFn: async ({ signal }) => (await status({ client: klienBrowser, signal, throwOnError: true })).data,
    initialData: awal,
    staleTime: 10_000,
    refetchInterval: 10_000,
  });
  const galat = error ? pesanGalat(error) : !data && !isFetched ? galatAwal : undefined;

  return (
    <div className="grid gap-4">
      {galat && (
        <PesanGalat
          aksi={
            <Tombol sibuk={isFetching} onClick={() => refetch()}>
              Coba lagi
            </Tombol>
          }
        >
          {galat} {data && `Data di bawah dari ${waktuWib(data.waktu)}.`}
        </PesanGalat>
      )}
      {data && (
        <dl className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
          <Baris nama="API">Versi {data.versi_api}</Baris>
          <Baris nama="Database">PostgreSQL {data.versi_database}</Baris>
          {data.layanan.map((l) => (
            <Baris key={l.nama} nama={NAMA[l.nama]}>
              <Lencana ragam={KONDISI[l.kondisi].ragam}>{KONDISI[l.kondisi].teks}</Lencana>
              {l.terakhir && <span className="text-redam">Terakhir berjalan {waktuWib(l.terakhir)}</span>}
            </Baris>
          ))}
          <Baris nama="Waktu database">
            <time dateTime={data.waktu}>{waktuWib(data.waktu)}</time>
          </Baris>
        </dl>
      )}
    </div>
  );
}

function Baris({ nama, children }: { nama: string; children: React.ReactNode }) {
  return (
    <div className="grid gap-1 py-4 sm:grid-cols-[12rem_1fr]">
      <dt className="text-redam">{nama}</dt>
      <dd className="flex flex-wrap items-center gap-x-3 gap-y-1 font-semibold tabular-nums">{children}</dd>
    </div>
  );
}
