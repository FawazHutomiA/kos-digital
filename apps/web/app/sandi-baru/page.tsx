import type { Metadata } from 'next';
import { HalamanKecil } from '@/komponen/halaman-kecil';
import { FormulirSandiBaru } from './formulir';

export const metadata: Metadata = { title: 'Kata sandi baru' };

export default function SandiBaru() {
  return (
    <HalamanKecil judul="Buat kata sandi baru">
      <FormulirSandiBaru />
    </HalamanKecil>
  );
}
