import type { Metadata } from 'next';
import { KonsolAdmin } from './konsol';

export const metadata: Metadata = { title: 'Admin platform', robots: { index: false } };

export default function Admin() {
  return <KonsolAdmin />;
}
