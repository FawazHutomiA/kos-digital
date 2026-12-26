'use client';

import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { KePilihan } from '@/komponen/ke-pilihan';
import { Lencana } from '@/komponen/lencana';
import { Kosong } from '@/komponen/pesan';
import { TampilanBangunan } from '@/komponen/tampilan-bangunan';
import type { Hunian } from '@/lib/api';
import { alamatPilihan, bacaPilihan, type Pilihan, susunDenah } from '@/lib/denah';
import { SEMUA_HUNIAN, WARNA_HUNIAN } from '@/lib/hunian';
import { isiSusunan, type Susunan, tata } from '@/lib/tata';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';
import { DaftarLantai, PanelKamar } from './panel';

export default function BangunanHalaman() {
  return (
    <Suspense fallback={<Memuat teks="Memuat bangunan" />}>
      <Bangunan />
    </Suspense>
  );
}

function Bangunan() {
  const { id: organisasi, peran } = useKos();
  const p = usePropertiIni();
  const cari = useSearchParams();
  const denah = useMemo(() => susunDenah(p), [p]);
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
    const alamat = alamatPilihan(baru);
    window.history.pushState(null, '', alamat === '?' ? window.location.pathname : alamat);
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
        <Keterangan hunian={SEMUA_HUNIAN.filter((h) => semua.some((k) => k.hunian === h))} />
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
function Keterangan({ hunian }: { hunian: Hunian[] }) {
  return (
    <ul aria-label="Arti warna" className="mb-3 flex flex-wrap gap-x-4 gap-y-2">
      {hunian.map((h) => (
        <li key={h} className="flex items-center gap-2">
          <span
            aria-hidden="true"
            className="size-5 rounded border-b-4"
            style={{ background: WARNA_HUNIAN[h].alas, borderColor: WARNA_HUNIAN[h].tepi }}
          />
          <Lencana ragam={h} />
        </li>
      ))}
    </ul>
  );
}
