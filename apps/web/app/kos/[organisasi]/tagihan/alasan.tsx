'use client';

import { Formulir } from '@/komponen/formulir';
import { Kolom } from '@/komponen/kolom';
import { isian } from '@/lib/isian';
import { galatKolom } from '@/lib/klien';
import { useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';

/** Pembatalan selalu meminta alasan, dan alasannya terlihat oleh penghuni. */
export function Alasan({
  judul,
  teks,
  kirim,
  onTutup,
}: {
  judul: string;
  teks: string;
  kirim: (alasan: string) => Promise<unknown>;
  onTutup: () => void;
}) {
  const ubah = useUbah(useKos().id, (f) => kirim(isian(f, 'alasan').alasan), onTutup);
  return (
    <Formulir judul={judul} teks={teks} bahaya kirim={ubah} onTutup={onTutup}>
      <Kolom
        label="Alasan"
        name="alasan"
        autoComplete="off"
        bantuan="Tidak bisa dikembalikan. Alasannya terlihat oleh penghuni."
        galat={galatKolom(ubah.error, 'alasan')}
      />
    </Formulir>
  );
}
