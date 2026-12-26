'use client';

import { type ComponentProps, useId } from 'react';

type Props = ComponentProps<'input'> & { label: string; bantuan?: string; galat?: string };

export function Kolom({ label, bantuan, galat, className = '', ...sisa }: Props) {
  const id = useId();
  const keterangan = galat ?? bantuan;
  return (
    <div className={className}>
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      <input
        {...sisa}
        id={id}
        aria-invalid={galat ? true : undefined}
        aria-describedby={keterangan ? `${id}-ket` : undefined}
        className="mt-1 block min-h-11 w-full rounded-lg border border-redam/60 bg-kertas px-3 aria-invalid:border-menunggak"
      />
      {/* Tinggi baris dijaga agar tombol di bawah tidak bergeser saat pesan muncul. */}
      <p id={`${id}-ket`} className={`mt-1 mb-3 min-h-5 text-[13px] ${galat ? 'text-menunggak' : 'text-redam'}`}>
        {keterangan}
      </p>
    </div>
  );
}
