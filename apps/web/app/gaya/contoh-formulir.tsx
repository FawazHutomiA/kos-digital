'use client';

import { useState } from 'react';
import { z } from 'zod';
import { Kolom } from '@/komponen/kolom';
import { Tombol } from '@/komponen/tombol';

const Kamar = z.object({
  nomor: z.string().regex(/^[A-Za-z0-9-]{1,6}$/, 'Isi 1–6 huruf, angka, atau tanda hubung.'),
  harga: z.coerce.number('Isi harga dengan angka.').int('Isi harga tanpa koma.').min(1, 'Isi harga lebih dari nol.'),
});

type Galat = Partial<Record<keyof z.infer<typeof Kamar>, string[]>>;

export function ContohFormulir() {
  const [galat, setGalat] = useState<Galat>({});
  const [hasil, setHasil] = useState('');

  function kirim(e: React.SubmitEvent<HTMLFormElement>) {
    e.preventDefault();
    const periksa = Kamar.safeParse(Object.fromEntries(new FormData(e.currentTarget)));
    setGalat(periksa.success ? {} : z.flattenError(periksa.error).fieldErrors);
    setHasil(
      periksa.success ? `Kamar ${periksa.data.nomor}, Rp${periksa.data.harga.toLocaleString('id-ID')} per bulan.` : '',
    );
  }

  return (
    <form noValidate onSubmit={kirim} className="max-w-sm">
      <Kolom label="Nomor kamar" name="nomor" bantuan="Contoh: 102 atau A-1" galat={galat.nomor?.[0]} />
      <Kolom label="Harga per bulan" name="harga" inputMode="numeric" galat={galat.harga?.[0]} className="mt-2" />
      <Tombol type="submit" ragam="utama" className="mt-2">
        Periksa isian
      </Tombol>
      <p role="status" className="mt-2 min-h-6 text-redam">
        {hasil}
      </p>
    </form>
  );
}
