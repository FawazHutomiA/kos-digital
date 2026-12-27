'use client';

import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { KePilihan } from '@/komponen/ke-pilihan';
import { Lencana } from '@/komponen/lencana';
import { Kosong } from '@/komponen/pesan';
import { TampilanBangunan } from '@/komponen/tampilan-bangunan';
import { kelasTombol } from '@/komponen/tombol';
import { alamatPilihan, bacaPilihan, bacaSorot, type Pilihan, susunDenah } from '@/lib/denah';
import { type Mode, type NamaWarna, SEMUA_WARNA, WARNA } from '@/lib/hunian';
import { useHitungBuka } from '@/lib/kos';
import { isiSusunan, type Susunan, tata } from '@/lib/tata';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';
import { DaftarLantai, PanelKamar } from './panel';

const NAMA_MODE: Record<Mode, string> = { pembayaran: 'Pembayaran', keluhan: 'Keluhan', hunian: 'Hunian' };

export default function BangunanHalaman() {
  return (
    <Suspense fallback={<Memuat teks="Memuat bangunan" />}>
      <Bangunan />
    </Suspense>
  );
}

function Bangunan() {
  const kos = useKos();
  const { id: organisasi, peran } = kos;
  const p = usePropertiIni();
  useHitungBuka(kos, 'bangunan_3d');
  const cari = useSearchParams();
  const [mode, setMode] = useState<Mode>(peran === 'penjaga' ? 'keluhan' : 'pembayaran');
  const sorot = bacaSorot(cari, p.kamar);
  const kunciSorot = sorot.join(',');
  const denah = useMemo(() => susunDenah(p, mode, kunciSorot ? kunciSorot.split(',') : []), [p, mode, kunciSorot]);
  const pilihan = bacaPilihan(cari, denah);
  const [coba, setCoba] = useState<{ kamar: string; susunan: Susunan } | null>(null);
  const judul = useRef<HTMLHeadingElement>(null);
  const fokus = useRef<'daftar' | 'gambar' | null>(null);

  const semua = denah.lantai.flatMap((l) => l.kamar);
  const kamar = semua.find((k) => k.id === pilihan.kamar);
  const susunan = kamar && coba?.kamar === kamar.id ? coba.susunan : 'tipe';
  const letak = useMemo(() => {
    if (!kamar) return [];
    return susunan === 'tipe' ? kamar.letak : tata(kamar.lebar, kamar.panjang, isiSusunan(kamar.barang, susunan)).letak;
  }, [kamar, susunan]);

  // Tautan yang ditekan hilang dari daftar, jadi fokus dipindah ke judul bagian yang baru.
  // Bila pilihannya dari gambar, layar tidak ikut bergeser supaya gambarnya tetap terlihat.
  const bagian = `${pilihan.lantai}|${pilihan.kamar}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: hanya saat bagian yang dibuka berganti.
  useEffect(() => {
    if (fokus.current) judul.current?.focus({ preventScroll: fokus.current === 'gambar' });
    fokus.current = null;
  }, [bagian]);

  const pilih = (dari: 'daftar' | 'gambar') => (baru: Pilihan) => {
    if (alamatPilihan(baru) === alamatPilihan(pilihan)) return;
    if (baru.kamar !== pilihan.kamar || baru.lantai !== pilihan.lantai) fokus.current = dari;
    const isi = new URLSearchParams(alamatPilihan(baru));
    if (kunciSorot) isi.set('sorot', kunciSorot);
    window.history.pushState(null, '', isi.size > 0 ? `?${isi}` : window.location.pathname);
  };

  if (semua.length === 0) {
    return (
      <Kosong judul="Belum ada kamar">
        Bangunan tergambar sendiri dari data kamar.{' '}
        {peran === 'owner' && (
          <Link href={`/kos/${organisasi}/properti/${p.id}`} className="font-semibold text-aksen underline">
            Tambahkan kamar dulu
          </Link>
        )}
      </Kosong>
    );
  }
  return (
    // Di ponsel gambarnya menempel di atas, supaya tetap terlihat saat mencoba susunan di bawahnya.
    <div className="lg:grid lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:gap-6">
      <div className="max-lg:contents lg:sticky lg:top-4 lg:min-w-0">
        {sorot.length > 0 && (
          <div role="status" className="mb-3 flex flex-wrap items-center gap-3 rounded-lg bg-aksen-muda px-4 py-2">
            <p className="min-w-0 flex-1 basis-60 break-words">
              Yang berwarna hanya kamar dari asisten:{' '}
              {semua
                .filter((k) => sorot.includes(k.id))
                .map((k) => k.nomor)
                .join(', ')}
            </p>
            <Link href={`/kos/${organisasi}/properti/${p.id}/bangunan`} className={kelasTombol()}>
              Warnai semua kamar
            </Link>
          </div>
        )}
        <nav aria-label="Lantai" className="mb-3 overflow-x-auto">
          <ul className="flex w-max gap-2 font-semibold">
            {[undefined, ...denah.lantai.map((l) => l.nomor)].map((l) => (
              <li key={l ?? 'semua'}>
                <KePilihan
                  pilihan={{ lantai: l }}
                  onPilih={pilih('gambar')}
                  aria-current={!kamar && pilihan.lantai === l ? 'true' : undefined}
                  className="inline-flex min-h-11 items-center rounded-lg border border-garis bg-kertas px-4 hover:border-redam aria-[current=true]:border-aksen aria-[current=true]:bg-aksen-muda aria-[current=true]:text-aksen"
                >
                  {l ? `Lantai ${l}` : 'Semua lantai'}
                </KePilihan>
              </li>
            ))}
          </ul>
        </nav>
        {peran !== 'penghuni' && (
          <fieldset className="mb-3 flex flex-wrap items-center gap-x-4">
            <legend className="float-left mr-4 font-semibold leading-11">Warna kamar</legend>
            {(Object.keys(NAMA_MODE) as Mode[]).map((m) => (
              <label key={m} className="flex min-h-11 items-center gap-2">
                <input
                  type="radio"
                  name="warna"
                  checked={mode === m}
                  onChange={() => setMode(m)}
                  className="size-5 flex-none"
                />
                {NAMA_MODE[m]}
              </label>
            ))}
          </fieldset>
        )}
        <Keterangan warna={SEMUA_WARNA.filter((w) => semua.some((k) => k.warna === w))} />
        <TampilanBangunan denah={denah} pilihan={pilihan} letak={letak} onPilih={pilih('gambar')} />
      </div>
      {kamar ? (
        <PanelKamar
          key={kamar.id}
          kamar={kamar}
          pilihan={pilihan}
          susunan={susunan}
          judul={judul}
          onPilih={pilih('daftar')}
          onSusunan={(s) => setCoba({ kamar: kamar.id, susunan: s })}
        />
      ) : (
        <DaftarLantai denah={denah} lantai={pilihan.lantai} judul={judul} onPilih={pilih('daftar')} />
      )}
    </div>
  );
}

/** Arti warna kamar di gambar, hanya untuk status yang ada di bangunan ini. */
function Keterangan({ warna }: { warna: Exclude<NamaWarna, 'lain'>[] }) {
  return (
    <ul aria-label="Arti warna" className="mb-3 flex flex-wrap gap-x-4 gap-y-2">
      {warna.map((h) => (
        <li key={h} className="flex items-center gap-2">
          <span
            aria-hidden="true"
            className="size-5 rounded border-b-4"
            style={{ background: WARNA[h].alas, borderColor: WARNA[h].tepi }}
          />
          <Lencana ragam={h} />
        </li>
      ))}
    </ul>
  );
}
