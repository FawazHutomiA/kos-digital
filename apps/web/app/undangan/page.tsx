import type { Metadata } from 'next';
import { HalamanKecil } from '@/komponen/halaman-kecil';
import { TerimaUndangan } from './terima';

export const metadata: Metadata = { title: 'Undangan' };

export default function Undangan() {
  return (
    <HalamanKecil judul="Undangan">
      <TerimaUndangan />
    </HalamanKecil>
  );
}
