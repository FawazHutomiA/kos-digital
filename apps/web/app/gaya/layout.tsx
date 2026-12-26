import { notFound } from 'next/navigation';

/** Halaman acuan untuk pengembangan. Tidak tersedia di server sungguhan. */
export default function KerangkaGaya({ children }: LayoutProps<'/gaya'>) {
  if (process.env.NODE_ENV === 'production') notFound();
  return children;
}
