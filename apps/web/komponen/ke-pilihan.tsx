'use client';

import type { ComponentProps } from 'react';
import { alamatPilihan, type Pilihan } from '@/lib/denah';

type Props = Omit<ComponentProps<'a'>, 'href' | 'onClick'> & { pilihan: Pilihan; onPilih: (p: Pilihan) => void };

/** Tautan sungguhan yang bisa dibuka di tab baru, tetapi tidak memuat ulang halaman saat diklik biasa. */
export function KePilihan({ pilihan, onPilih, ...sisa }: Props) {
  return (
    <a
      {...sisa}
      href={alamatPilihan(pilihan)}
      onClick={(e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        onPilih(pilihan);
      }}
    />
  );
}
