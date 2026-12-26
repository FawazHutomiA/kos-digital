'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Bagikan } from '@/komponen/bagikan';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { PilihProperti, propertiTerpilih } from '@/komponen/pilih-properti';
import { Tombol } from '@/komponen/tombol';
import { batalkanUndangan, buatUndangan, daftarUndangan, type Peran } from '@/lib/api';
import { waktuWib } from '@/lib/format';
import { api, galatKolom, galatUmum, pesanGalat } from '@/lib/klien';
import { useProperti } from '@/lib/kos';
import { NAMA_PERAN } from '@/lib/saya';
import { useKos } from '../kerangka';

export default function UndanganHalaman() {
  const { id: organisasi, peran } = useKos();
  const klien = useQueryClient();
  const queryKey = ['kos', organisasi, 'undangan'];
  const [token, setToken] = useState<string>();
  const { data, error } = useQuery({
    queryKey,
    queryFn: async ({ signal }) => (await daftarUndangan({ ...api, signal, path: { organisasi } })).data,
  });
  const segarkan = () => klien.invalidateQueries({ queryKey });
  const batal = useMutation({
    mutationFn: (undangan: string) => batalkanUndangan({ ...api, path: { organisasi, undangan } }),
    onSettled: segarkan,
  });
  const galat = error ?? batal.error;
  return (
    <div className="grid gap-8">
      {token ? (
        <Bagikan
          judul="Undangan siap dibagikan"
          tautan={`${window.location.origin}/undangan#${token}`}
          onTutup={() => setToken(undefined)}
        >
          Minta orangnya memindai kode ini, atau kirim tautannya. Hanya bisa dipakai satu kali, berlaku 3 hari, dan
          tidak akan ditampilkan lagi.
        </Bagikan>
      ) : (
        <UndanganBaru
          organisasi={organisasi}
          pilihan={peran === 'owner' ? ['penjaga', 'penghuni', 'owner'] : ['penghuni']}
          onJadi={(t) => {
            setToken(t);
            segarkan();
          }}
        />
      )}
      <section>
        <h2 className="mb-3 font-bold text-lg">Belum dipakai</h2>
        {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
        {!data && !error && <Memuat teks="Memuat undangan" />}
        {data?.length === 0 && <Kosong judul="Tidak ada undangan">Undangan yang belum dipakai muncul di sini.</Kosong>}
        {data && data.length > 0 && (
          <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
            {data.map((u) => (
              <li key={u.id} className="flex flex-wrap items-center justify-between gap-3 py-4">
                <div>
                  <p className="font-semibold">
                    {NAMA_PERAN[u.peran]}
                    {u.properti.length > 0 && ` · ${u.properti.join(', ')}`}
                  </p>
                  <p className="text-redam">
                    Dibuat {u.pengundang}, berlaku sampai {waktuWib(u.kedaluwarsa)}
                  </p>
                </div>
                <Tombol sibuk={batal.isPending && batal.variables === u.id} onClick={() => batal.mutate(u.id)}>
                  Batalkan
                </Tombol>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

const KETERANGAN: Record<Peran, string> = {
  owner: 'Akses penuh ke semua properti, termasuk mencabut akses Anda.',
  penjaga: 'Hanya properti yang ditugaskan. Harga sewa dan nominal tagihan disembunyikan kecuali Anda izinkan.',
  penghuni: 'Hanya kamar, tagihan, dan keluhannya sendiri.',
};

function UndanganBaru({
  organisasi,
  pilihan,
  onJadi,
}: {
  organisasi: string;
  pilihan: Peran[];
  onJadi: (token: string) => void;
}) {
  const [peran, setPeran] = useState<Peran>(pilihan[0] ?? 'penghuni');
  const properti = useProperti(organisasi);
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) =>
      (await buatUndangan({ ...api, path: { organisasi }, body: { peran, properti: propertiTerpilih(f) } })).data,
    onSuccess: ({ token }) => onJadi(token),
  });
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      className="max-w-lg"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h2 className="mb-3 font-bold text-lg">Undang orang</h2>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <fieldset>
        <legend className="font-semibold">Sebagai</legend>
        {pilihan.map((p) => (
          <label key={p} className="flex gap-3 py-2">
            <input
              type="radio"
              name="peran"
              value={p}
              checked={peran === p}
              onChange={() => setPeran(p)}
              className="mt-0.5 size-5 flex-none"
            />
            <span>
              <span className="font-semibold">{NAMA_PERAN[p]}</span>
              <span className="block text-redam">{KETERANGAN[p]}</span>
            </span>
          </label>
        ))}
      </fieldset>
      {peran !== 'owner' && properti.data && (
        <div className="mt-3">
          <PilihProperti
            key={peran}
            judul={peran === 'penghuni' ? 'Tinggal di' : 'Bertugas di'}
            properti={properti.data}
            banyak={peran === 'penjaga'}
            galat={galatKolom(kirim.error, 'properti')}
          />
        </div>
      )}
      <Tombol type="submit" ragam="utama" sibuk={kirim.isPending} className="mt-4">
        Buat undangan
      </Tombol>
    </form>
  );
}
