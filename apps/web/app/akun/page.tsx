import type { Metadata } from 'next';
import { Akun } from './akun';

export const metadata: Metadata = { title: 'Akun' };

export default function AkunHalaman() {
  return <Akun />;
}
