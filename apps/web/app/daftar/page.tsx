import type { Metadata } from 'next';
import { HalamanKecil } from '@/komponen/halaman-kecil';
import { FormulirDaftar } from './formulir';

export const metadata: Metadata = { title: 'Daftar' };

export default function Daftar() {
  return (
    <HalamanKecil judul="Daftar sebagai owner">
      <FormulirDaftar />
    </HalamanKecil>
  );
}
