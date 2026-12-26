'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Bagikan } from '@/komponen/bagikan';
import { Memuat } from '@/komponen/halaman-kecil';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { PesanGalat } from '@/komponen/pesan';
import { PilihProperti, propertiTerpilih } from '@/komponen/pilih-properti';
import { Tombol } from '@/komponen/tombol';
import {
  type AnggotaOrganisasi,
  aturAnggota,
  buatTautanSandi,
  cabutAnggota,
  daftarAnggota,
  type Properti,
} from '@/lib/api';
import { api, pesanGalat } from '@/lib/klien';
import { useProperti } from '@/lib/kos';
import { NAMA_PERAN } from '@/lib/saya';
import { useKos } from '../kerangka';

export default function AnggotaHalaman() {
  const { id: organisasi } = useKos();
  const properti = useProperti(organisasi);
  const { data, error } = useQuery({
    queryKey: ['kos', organisasi, 'anggota'],
    queryFn: async ({ signal }) => (await daftarAnggota({ ...api, signal, path: { organisasi } })).data,
  });
  const galat = error ?? properti.error;
  if (galat) return <PesanGalat>{pesanGalat(galat)}</PesanGalat>;
  if (!data || !properti.data) return <Memuat teks="Memuat anggota" />;
  return (
    <ul className="grid gap-3">
      {data.map((a) => (
        <Anggota key={a.id} organisasi={organisasi} anggota={a} properti={properti.data} />
      ))}
    </ul>
  );
}

function Anggota({
  organisasi,
  anggota: a,
  properti,
}: {
  organisasi: string;
  anggota: AnggotaOrganisasi;
  properti: Properti[];
}) {
  const klien = useQueryClient();
  const [ubah, setUbah] = useState(false);
  const path = { organisasi, anggota: a.id };
  const segarkan = () => klien.invalidateQueries({ queryKey: ['kos', organisasi] });
  const atur = useMutation({
    mutationFn: (f: HTMLFormElement) =>
      aturAnggota({
        ...api,
        path,
        body: { properti: propertiTerpilih(f), lihat_nominal: new FormData(f).has('lihat_nominal') },
      }),
    onSuccess: () => {
      setUbah(false);
      return segarkan();
    },
  });
  const cabut = useMutation({ mutationFn: () => cabutAnggota({ ...api, path }), onSuccess: segarkan });
  const sandi = useMutation({ mutationFn: async () => (await buatTautanSandi({ ...api, path })).data });
  const galat = atur.error ?? cabut.error ?? sandi.error;
  const nama = properti.filter((p) => a.properti.includes(p.id)).map((p) => p.nama);

  return (
    <li aria-label={a.nama} className="grid gap-4 rounded-xl border border-garis bg-kertas p-5">
      <div>
        <p className="font-bold text-lg">
          {a.nama} {a.saya && <span className="font-normal text-base text-redam">(Anda)</span>}
        </p>
        <p className="text-redam">{[NAMA_PERAN[a.peran], a.nomor_hp, a.email].filter(Boolean).join(' · ')}</p>
        {a.peran !== 'owner' && (
          <p className="mt-2">
            {nama.length > 0 ? nama.join(', ') : 'Belum ditugaskan ke properti mana pun'}
            {a.peran === 'penjaga' &&
              (a.lihat_nominal
                ? '. Boleh melihat harga sewa dan nominal tagihan.'
                : '. Harga sewa dan nominal tagihan disembunyikan.')}
          </p>
        )}
      </div>
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      {sandi.data && (
        <Bagikan
          judul={`Kata sandi baru untuk ${a.nama}`}
          tautan={`${window.location.origin}/sandi-baru#${sandi.data.token}`}
          onTutup={sandi.reset}
        >
          Berikan hanya kepada {a.nama}. Tautan ini berlaku 1 hari dan hanya bisa dipakai satu kali.
        </Bagikan>
      )}
      {ubah && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            atur.mutate(e.currentTarget);
          }}
        >
          <PilihProperti
            judul={a.peran === 'penghuni' ? 'Tinggal di' : 'Bertugas di'}
            properti={properti}
            banyak={a.peran === 'penjaga'}
            awal={a.properti}
          />
          {a.peran === 'penjaga' && (
            <label className="mt-2 flex min-h-11 items-center gap-3">
              <input type="checkbox" name="lihat_nominal" defaultChecked={a.lihat_nominal} className="size-5" />
              Boleh melihat harga sewa dan nominal tagihan
            </label>
          )}
          <div className="mt-3 flex flex-wrap gap-3">
            <Tombol type="submit" ragam="utama" sibuk={atur.isPending}>
              Simpan
            </Tombol>
            <Tombol onClick={() => setUbah(false)}>Batal</Tombol>
          </div>
        </form>
      )}
      {!a.saya && !ubah && !sandi.data && (
        <div className="flex flex-wrap gap-3">
          {a.peran !== 'owner' && (
            <>
              <Tombol onClick={() => setUbah(true)}>Atur tugas</Tombol>
              <Tombol sibuk={sandi.isPending} onClick={() => sandi.mutate()}>
                Buat kata sandi baru
              </Tombol>
            </>
          )}
          <Konfirmasi
            tombol="Cabut akses"
            judul={`Cabut akses ${a.nama}?`}
            sibuk={cabut.isPending}
            onSetuju={() => cabut.mutate()}
          >
            {a.nama} langsung dikeluarkan dari semua perangkatnya dan tidak bisa membuka kos ini lagi. Anda bisa
            mengundangnya kembali kapan saja.
          </Konfirmasi>
        </div>
      )}
    </li>
  );
}
