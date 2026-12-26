'use client';

import dynamic from 'next/dynamic';
import { useState } from 'react';
import { Lencana } from '@/komponen/lencana';
import { Tombol } from '@/komponen/tombol';

// three.js hanya diunduh saat halaman ini dibuka.
const Kamar = dynamic(() => import('./kamar'), {
  ssr: false,
  loading: () => <p role="status">Menyiapkan tampilan 3D…</p>,
});

export const URUTAN = ['lunas', 'segera', 'menunggak', 'kosong'] as const;

export function Panggung() {
  const [i, setI] = useState(0);
  const status = URUTAN[i] ?? 'lunas';
  const ganti = () => setI((n) => (n + 1) % URUTAN.length);
  return (
    <>
      <div className="h-96 overflow-hidden rounded-xl border border-garis bg-[#dfe5ea]">
        <Kamar status={status} onKlik={ganti} />
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-3">
        <Tombol onClick={ganti}>Ganti status</Tombol>
        <Lencana ragam={status} />
      </div>
    </>
  );
}
