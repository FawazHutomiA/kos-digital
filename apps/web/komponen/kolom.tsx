'use client';

import { type ComponentProps, type RefObject, useEffect, useId, useRef } from 'react';

type Bersama = { label: string; bantuan?: string; galat?: string };

const KELAS =
  'mt-1 block min-h-11 w-full rounded-lg border border-redam/60 bg-kertas px-3 aria-invalid:border-menunggak';

export function Kolom({ label, bantuan, galat, className, ...sisa }: ComponentProps<'input'> & Bersama) {
  const { ref, atribut, ...bingkai } = useIsian<HTMLInputElement>({ label, bantuan, galat });
  return (
    <Bingkai {...bingkai} className={className}>
      <input {...sisa} {...atribut} ref={ref} className={KELAS} />
    </Bingkai>
  );
}

export function KolomTeks({ label, bantuan, galat, className, ...sisa }: ComponentProps<'textarea'> & Bersama) {
  const { ref, atribut, ...bingkai } = useIsian<HTMLTextAreaElement>({ label, bantuan, galat });
  return (
    <Bingkai {...bingkai} className={className}>
      <textarea rows={3} {...sisa} {...atribut} ref={ref} className={`${KELAS} py-2`} />
    </Bingkai>
  );
}

export function Pilihan({ label, bantuan, galat, className, ...sisa }: ComponentProps<'select'> & Bersama) {
  const { ref, atribut, ...bingkai } = useIsian<HTMLSelectElement>({ label, bantuan, galat });
  return (
    <Bingkai {...bingkai} className={className}>
      <select {...sisa} {...atribut} ref={ref} className={KELAS} />
    </Bingkai>
  );
}

function useIsian<T extends HTMLElement>({ label, bantuan, galat }: Bersama) {
  const id = useId();
  const ref: RefObject<T | null> = useRef(null);
  // API menunjuk satu isian yang salah. Di ponsel isian itu bisa berada di luar layar.
  useEffect(() => {
    if (galat) ref.current?.focus();
  }, [galat]);
  const keterangan = galat ?? bantuan;
  const atribut = {
    id,
    'aria-invalid': galat ? true : undefined,
    'aria-describedby': keterangan ? `${id}-ket` : undefined,
  };
  return { ref, atribut, id, label, keterangan, salah: Boolean(galat) };
}

function Bingkai({
  id,
  label,
  keterangan,
  salah,
  className = '',
  children,
}: {
  id: string;
  label: string;
  keterangan?: string;
  salah: boolean;
  className?: string;
  children: React.ReactNode;
}) {
  return (
    <div className={className}>
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      {children}
      {/* Tinggi baris dijaga agar tombol di bawah tidak bergeser saat pesan muncul. */}
      <p id={`${id}-ket`} className={`mt-1 mb-3 min-h-5 text-[13px] ${salah ? 'text-menunggak' : 'text-redam'}`}>
        {keterangan}
      </p>
    </div>
  );
}
