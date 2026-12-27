'use client';

import { useState } from 'react';
import { Kolom } from './kolom';

/** Kode dari aplikasi autentikator, atau kode cadangan bila HP-nya tidak ada. */
export function KolomKode({ galat, fokus }: { galat?: string; fokus?: boolean }) {
  const [cadangan, setCadangan] = useState(false);
  return (
    <div className="mt-3">
      <Kolom
        key={String(cadangan)}
        label={cadangan ? 'Kode cadangan' : 'Kode verifikasi'}
        name="kode"
        bantuan={
          cadangan
            ? 'Salah satu kode yang Anda simpan. Setiap kode hanya berlaku sekali.'
            : 'Enam angka dari aplikasi autentikator di HP Anda.'
        }
        galat={galat}
        inputMode={cadangan ? 'text' : 'numeric'}
        autoComplete={cadangan ? 'off' : 'one-time-code'}
        autoCapitalize={cadangan ? 'characters' : 'none'}
        spellCheck={false}
        autoFocus={fokus || cadangan}
      />
      <button
        type="button"
        onClick={() => setCadangan(!cadangan)}
        className="-mt-2 mb-3 inline-flex min-h-11 items-center font-semibold text-aksen underline"
      >
        {cadangan ? 'Pakai kode dari aplikasi' : 'Pakai kode cadangan'}
      </button>
    </div>
  );
}
