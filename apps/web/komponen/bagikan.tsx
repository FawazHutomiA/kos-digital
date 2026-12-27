'use client';

import { useState } from 'react';
import { encode } from 'uqr';
import { Tombol } from './tombol';

/** Tautan rahasia yang baru dibuat, sebagai kode QR dan teks. */
export function Bagikan({
  judul,
  tautan,
  children,
  onTutup,
}: {
  judul: string;
  tautan: string;
  children: React.ReactNode;
  onTutup: () => void;
}) {
  const [tersalin, setTersalin] = useState<boolean>();
  const salin = () =>
    navigator.clipboard.writeText(tautan).then(
      () => setTersalin(true),
      () => setTersalin(false),
    );
  return (
    <section aria-label={judul} className="rounded-xl border-2 border-aksen bg-kertas p-5">
      <h2 className="font-bold text-lg">{judul}</h2>
      <div className="mt-3 flex flex-wrap items-start gap-5">
        <KodeQr isi={tautan} />
        <div className="min-w-0 flex-1 basis-64">
          <p>{children}</p>
          <input
            readOnly
            value={tautan}
            aria-label="Tautan"
            onFocus={(e) => e.target.select()}
            className="mt-3 block min-h-11 w-full rounded-lg border border-redam/60 bg-latar px-3"
          />
          <div className="mt-3 flex flex-wrap items-center gap-3">
            <Tombol ragam="utama" onClick={salin}>
              Salin tautan
            </Tombol>
            <Tombol onClick={onTutup}>Selesai</Tombol>
            <span role="status" className="text-redam">
              {tersalin === true && 'Tautan tersalin.'}
              {tersalin === false && 'Tidak bisa menyalin. Pilih teksnya, lalu salin sendiri.'}
            </span>
          </div>
        </div>
      </div>
    </section>
  );
}

export function KodeQr({ isi, label = 'Kode QR berisi tautan yang sama' }: { isi: string; label?: string }) {
  const { data, size } = encode(isi, { ecc: 'M', border: 2 });
  const titik = data.flatMap((baris, y) => baris.flatMap((hitam, x) => (hitam ? [`M${x} ${y}h1v1h-1z`] : [])));
  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
      className="size-52 flex-none bg-white"
    >
      <path d={titik.join('')} fill="#000" />
    </svg>
  );
}
