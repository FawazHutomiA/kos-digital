'use client';

import { type ComponentProps, useState } from 'react';
import { Kolom } from './kolom';

/** Kata sandi bisa ditampilkan, karena salah ketik di HP sulit disadari. */
export function KolomSandi(props: Omit<ComponentProps<typeof Kolom>, 'type'>) {
  const [tampil, setTampil] = useState(false);
  return (
    <div>
      <Kolom {...props} type={tampil ? 'text' : 'password'} autoCapitalize="none" spellCheck={false} />
      <label className="-mt-2 mb-3 flex min-h-8 items-center gap-2 text-[13px]">
        <input type="checkbox" checked={tampil} onChange={(e) => setTampil(e.target.checked)} className="size-4" />
        Tampilkan kata sandi
      </label>
    </div>
  );
}
