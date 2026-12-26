import type { Metadata, Viewport } from 'next';
import Link from 'next/link';
import './globals.css';
import { Penyedia } from './penyedia';

export const metadata: Metadata = { title: { default: 'Kos Digital', template: '%s · Kos Digital' } };
export const viewport: Viewport = { themeColor: '#ffffff' };

export default function Kerangka({ children }: LayoutProps<'/'>) {
  return (
    <html lang="id">
      <body>
        <a href="#isi" className="absolute left-2 -translate-y-full bg-kertas p-3 focus:translate-y-2">
          Langsung ke isi
        </a>
        <header className="border-garis border-b bg-kertas">
          <div className="mx-auto flex min-h-14 max-w-5xl flex-wrap items-center gap-x-6 px-5">
            <Link href="/" className="py-3 font-extrabold text-[17px]">
              Kos Digital
            </Link>
            <nav aria-label="Utama" className="flex gap-5 font-semibold text-redam">
              <Link href="/" className="py-3 hover:text-tinta">
                Status
              </Link>
              {process.env.NODE_ENV !== 'production' && (
                <Link href="/gaya" className="py-3 hover:text-tinta">
                  Dasar desain
                </Link>
              )}
            </nav>
          </div>
        </header>
        <main id="isi" className="mx-auto max-w-5xl px-5 py-8">
          <Penyedia>{children}</Penyedia>
        </main>
      </body>
    </html>
  );
}
