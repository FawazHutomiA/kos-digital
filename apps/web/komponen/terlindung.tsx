'use client';

import { usePathname, useRouter } from 'next/navigation';
import { useEffect } from 'react';
import type { Saya } from '@/lib/api';
import { pesanGalat } from '@/lib/klien';
import { useSaya } from '@/lib/saya';
import { Memuat } from './halaman-kecil';
import { PesanGalat } from './pesan';
import { Tombol } from './tombol';

/**
 * Menunggu akun terbaca, dan mengarahkan ke halaman masuk bila belum ada.
 * Ini hanya kenyamanan. Yang menjaga datanya adalah API.
 */
export function Terlindung({ children }: { children: (saya: Saya) => React.ReactNode }) {
  const { data, error, isFetching, refetch } = useSaya();
  const router = useRouter();
  const path = usePathname();
  const belumMasuk = data === null;
  useEffect(() => {
    if (belumMasuk) router.replace(`/masuk?ke=${encodeURIComponent(path + window.location.search)}`);
  }, [belumMasuk, path, router]);

  if (data) return children(data);
  if (error) {
    return (
      <PesanGalat
        aksi={
          <Tombol sibuk={isFetching} onClick={() => refetch()}>
            Coba lagi
          </Tombol>
        }
      >
        {pesanGalat(error)}
      </PesanGalat>
    );
  }
  return <Memuat teks="Memeriksa akun" />;
}
