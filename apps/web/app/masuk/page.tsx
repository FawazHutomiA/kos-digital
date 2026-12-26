import type { Metadata } from 'next';
import { Suspense } from 'react';
import { HalamanKecil } from '@/komponen/halaman-kecil';
import { FormulirMasuk } from './formulir';

export const metadata: Metadata = { title: 'Masuk' };

export default function Masuk() {
  return (
    <HalamanKecil judul="Masuk">
      <Suspense>
        <FormulirMasuk />
      </Suspense>
    </HalamanKecil>
  );
}
