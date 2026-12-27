'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useState } from 'react';
import { Kolom } from '@/komponen/kolom';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { PilihLantai, PilihTipe } from '@/komponen/pilih-letak';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { type Kamar, tambahKamar } from '@/lib/api';
import { bacaBulat, bacaNomor, rupiah } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { useHitungBuka, useSegarkan } from '@/lib/kos';
import { useKos } from '../../kerangka';
import { usePropertiIni } from './kerangka-properti';

export default function KamarHalaman() {
  const kos = useKos();
  const { id: organisasi, peran } = kos;
  const p = usePropertiIni();
  useHitungBuka(kos, 'daftar_kamar');
  const owner = peran === 'owner';
  const pangkal = `/kos/${organisasi}/properti/${p.id}`;
  const aktif = p.kamar.filter((k) => !k.diarsipkan);
  const arsip = p.kamar.filter((k) => k.diarsipkan);
  const lantai = [...new Set(aktif.map((k) => k.lantai))];
  return (
    <div className="grid gap-8">
      {aktif.length === 0 && (
        <Kosong judul="Belum ada kamar">
          {!owner && 'Owner belum memasukkan kamar di properti ini.'}
          {owner && p.tipe.length > 0 && 'Tambahkan satu per satu, atau impor semuanya dari file.'}
          {owner && p.tipe.length === 0 && (
            <>
              Kamar mengambil ukuran, harga, dan barang dari tipenya.{' '}
              <Link href={`${pangkal}/tipe`} className="font-semibold text-aksen underline">
                Buat tipe kamar dulu
              </Link>
            </>
          )}
        </Kosong>
      )}
      {lantai.map((l) => (
        <section key={l} aria-label={`Lantai ${l}`}>
          <h3 className="mb-3 font-bold text-lg">Lantai {l}</h3>
          <DaftarKamar kamar={aktif.filter((k) => k.lantai === l)} />
        </section>
      ))}
      {owner && p.tipe.length > 0 && (
        <div className="flex flex-wrap items-start gap-3">
          <KamarBaru />
          <Link href={`${pangkal}/impor`} className={kelasTombol()}>
            Impor dari file
          </Link>
        </div>
      )}
      {arsip.length > 0 && (
        <details>
          <summary className="flex min-h-11 cursor-pointer items-center font-semibold text-redam">
            Arsip ({arsip.length} kamar)
          </summary>
          <div className="mt-3">
            <DaftarKamar kamar={arsip} />
          </div>
        </details>
      )}
    </div>
  );
}

function DaftarKamar({ kamar }: { kamar: Kamar[] }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  return (
    <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
      {kamar.map((k) => (
        <li key={k.id}>
          <Link
            href={`/kos/${organisasi}/properti/${p.id}/kamar/${k.id}`}
            className="block h-full rounded-xl border border-garis bg-kertas px-4 py-3 hover:border-redam"
          >
            <span className="block break-all font-bold text-lg">{k.nomor}</span>
            <span className="block text-redam">{p.tipe.find((t) => t.id === k.tipe)?.nama}</span>
            {k.harga !== null && <span className="block">{rupiah(k.harga)}</span>}
            {k.hunian && (
              <span className="mt-2 block">
                <Lencana ragam={k.hunian} />
              </span>
            )}
            {k.keluhan > 0 && (
              <span className="mt-1 block">
                <Lencana ragam="rusak" />
              </span>
            )}
            {k.penghuni && <span className="mt-1 block break-words">{k.penghuni}</span>}
            {k.pembayaran && (
              <span className="mt-1 block">
                <Lencana ragam={k.pembayaran} />
              </span>
            )}
          </Link>
        </li>
      ))}
    </ul>
  );
}

function KamarBaru() {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const [buka, setBuka] = useState(false);
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const { lantai, tipe, nomor } = isian(f, 'lantai', 'tipe', 'nomor');
      const body = { lantai: bacaBulat(lantai), tipe, daftar_nomor: bacaNomor(nomor) };
      return tambahKamar({ ...api, path: { organisasi, properti: p.id }, body });
    },
    onSuccess: async () => {
      await segarkan();
      setBuka(false);
    },
  });
  const umum = galatUmum(kirim.error);
  if (!buka) {
    return (
      <Tombol
        onClick={() => {
          kirim.reset();
          setBuka(true);
        }}
      >
        Tambah kamar
      </Tombol>
    );
  }
  return (
    <form
      noValidate
      className="w-full max-w-lg rounded-xl border border-garis bg-kertas p-5"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h3 className="mb-3 font-bold text-lg">Tambah kamar</h3>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom
        label="Nomor kamar"
        name="nomor"
        autoComplete="off"
        bantuan="Beberapa sekaligus boleh. Contoh: 105, 106, 107"
        galat={galatKolom(kirim.error, 'daftar_nomor')}
      />
      <div className="grid gap-x-4 sm:grid-cols-2">
        <PilihLantai jumlah={p.jumlah_lantai} galat={galatKolom(kirim.error, 'lantai')} />
        <PilihTipe tipe={p.tipe} />
      </div>
      <div className="flex flex-wrap gap-3">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Tambah
        </Tombol>
        <Tombol onClick={() => setBuka(false)}>Batal</Tombol>
      </div>
    </form>
  );
}
