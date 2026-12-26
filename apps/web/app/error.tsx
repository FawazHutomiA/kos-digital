'use client';

import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';

export default function Galat({ reset }: { reset: () => void }) {
  return (
    <PesanGalat aksi={<Tombol onClick={reset}>Muat ulang bagian ini</Tombol>}>
      Halaman ini gagal ditampilkan. Data Anda tidak berubah.
    </PesanGalat>
  );
}
