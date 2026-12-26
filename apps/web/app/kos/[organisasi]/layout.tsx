import { Suspense } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { KerangkaKos } from './kerangka';

export default function Kerangka({ children }: { children: React.ReactNode }) {
  return (
    <Suspense fallback={<Memuat teks="Membuka kos" />}>
      <KerangkaKos>{children}</KerangkaKos>
    </Suspense>
  );
}
