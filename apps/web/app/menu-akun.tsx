'use client';

import Link from 'next/link';
import { useSaya } from '@/lib/saya';

export function MenuAkun() {
  const { data } = useSaya();
  // Tempatnya dijaga supaya kepala halaman tidak bergeser saat akun selesai dibaca.
  return (
    <div className="ml-auto flex min-h-11 items-center gap-5 font-semibold text-redam">
      {data === null && (
        <Link href="/masuk" className="py-3 hover:text-tinta">
          Masuk
        </Link>
      )}
      {data && (
        <>
          {data.admin && (
            <Link href="/admin" className="py-3 hover:text-tinta">
              Admin
            </Link>
          )}
          <Link href="/kos" className="py-3 hover:text-tinta">
            Kos saya
          </Link>
          <Link href="/akun" className="max-w-40 truncate py-3 hover:text-tinta">
            {data.nama}
          </Link>
        </>
      )}
    </div>
  );
}
