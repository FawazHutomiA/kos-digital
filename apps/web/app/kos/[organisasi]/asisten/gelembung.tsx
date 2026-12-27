'use client';

import Link from 'next/link';
import { useEffect, useRef } from 'react';
import { PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import type { BarisKartu, Kartu } from '@/lib/api';
import type { Pesan } from '@/lib/asisten';
import { rupiah } from '@/lib/bangunan';
import { useKos } from '../kerangka';

export function Gelembung({ pesan: p }: { pesan: Pesan }) {
  const { id: organisasi } = useKos();
  const ref = useRef<HTMLLIElement>(null);
  const baru = p.proses !== undefined;
  // Hanya saat jawabannya mulai, supaya pengguna bebas menggeser selama jawabannya ditulis.
  useEffect(() => {
    if (baru) ref.current?.scrollIntoView({ block: 'center' });
  }, [baru]);
  if (p.dariSaya) {
    return (
      <li className="max-w-[85%] justify-self-end whitespace-pre-line break-words rounded-xl bg-aksen-muda px-4 py-3">
        <span className="sr-only">Anda: </span>
        {p.teks}
      </li>
    );
  }
  return (
    <li ref={ref} className="grid min-w-0 gap-3">
      {/* Jawaban cepat sudah tertulis di kartunya. */}
      {p.teks && p.teks !== p.kartu[0]?.kalimat && (
        <p className="whitespace-pre-line break-words">
          <span className="sr-only">Asisten: </span>
          {p.teks.replaceAll('**', '')}
        </p>
      )}
      {p.kartu.map((k, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: kartu hanya bertambah di akhir.
        <KartuData key={i} kartu={k} />
      ))}
      {p.sorot && (
        <Link
          href={`/kos/${organisasi}/properti/${p.sorot.properti}/bangunan?sorot=${p.sorot.kamar.join(',')}`}
          className={`${kelasTombol()} justify-self-start`}
        >
          Lihat kamar {p.sorot.nomor.join(', ')} di 3D
        </Link>
      )}
      {p.proses && (
        <p role="status" className="flex items-center gap-2 text-redam">
          <span
            aria-hidden="true"
            className="size-4 flex-none animate-spin rounded-full border-2 border-current border-r-transparent"
          />
          {p.proses}…
        </p>
      )}
      {p.periksaAngka && (
        <p className="rounded-lg bg-segera-muda px-4 py-3">
          Ada nominal di jawaban ini yang tidak ditemukan di data. Pakai angka di kartu datanya.
        </p>
      )}
      {p.terpotong && <p className="text-redam">Jawabannya terlalu panjang, jadi berhenti di sini.</p>}
      {p.galat && <PesanGalat>{p.galat}</PesanGalat>}
    </li>
  );
}

function KartuData({ kartu: k }: { kartu: Kartu }) {
  const { id: organisasi } = useKos();
  return (
    <article aria-label={k.judul} className="overflow-hidden rounded-xl border border-garis bg-kertas">
      <h3 className="px-4 pt-3 font-bold">{k.judul}</h3>
      <p className="px-4 pb-3 text-redam">{k.kalimat}</p>
      {k.baris.length > 0 && (
        <ul className="divide-y divide-garis border-garis border-t">
          {k.baris.map((b, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: isinya tidak pernah berubah.
            <li key={i}>
              {b.tujuan ? (
                <Link href={`/kos/${organisasi}${b.tujuan}`} className="block hover:bg-latar">
                  <IsiBaris baris={b} />
                </Link>
              ) : (
                <IsiBaris baris={b} />
              )}
            </li>
          ))}
        </ul>
      )}
      {(k.tujuan || k.lebih > 0) && (
        <p className="flex min-h-11 flex-wrap items-center gap-x-3 border-garis border-t px-4 py-1">
          {k.lebih > 0 && <span className="text-redam">{k.lebih} lagi tidak ditampilkan.</span>}
          {k.tujuan && (
            <Link
              href={`/kos/${organisasi}${k.tujuan}`}
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              Buka halamannya
            </Link>
          )}
        </p>
      )}
    </article>
  );
}

function IsiBaris({ baris: b }: { baris: BarisKartu }) {
  return (
    <span className="flex min-h-11 items-center justify-between gap-3 px-4 py-2">
      <span className="min-w-0">
        <span className="block break-words font-semibold">{b.judul}</span>
        <span className="block break-words text-redam">{b.keterangan}</span>
      </span>
      {b.rupiah !== null && <span className="flex-none font-semibold">{rupiah(b.rupiah)}</span>}
    </span>
  );
}
