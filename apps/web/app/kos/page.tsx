import type { Metadata } from 'next';
import { PilihKos } from './pilih';

export const metadata: Metadata = { title: 'Kos saya' };

export default function KosSaya() {
  return <PilihKos />;
}
