'use client';

import { useState } from 'react';
import type { Penghuni } from '@/lib/api';
import { isian } from '@/lib/isian';
import { galatKolom } from '@/lib/klien';
import { Kolom } from './kolom';

/** Data diri penghuni. Dipakai saat masuk dan saat datanya dibetulkan. */
export function IsianDataPenghuni({ awal, galat }: { awal?: Penghuni; galat: unknown }) {
  const [anak, setAnak] = useState(Boolean(awal?.wali));
  return (
    <>
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          label="Nama penghuni"
          name="nama"
          autoComplete="off"
          defaultValue={awal?.nama}
          galat={galatKolom(galat, 'nama')}
        />
        <Kolom
          label="Nomor HP penghuni"
          name="nomor_hp"
          inputMode="tel"
          autoComplete="off"
          defaultValue={awal?.nomor_hp ?? undefined}
          bantuan="Contoh: 0812 3456 7890"
          galat={galatKolom(galat, 'nomor_hp')}
        />
      </div>
      <label className="mb-3 flex min-h-11 items-center gap-3">
        <input
          type="checkbox"
          name="anak"
          checked={anak}
          onChange={(e) => setAnak(e.target.checked)}
          className="size-5 flex-none"
        />
        Penghuni berusia di bawah 18 tahun
      </label>
      {anak && (
        <div className="grid gap-x-4 sm:grid-cols-2">
          <Kolom
            label="Nama orang tua atau wali"
            name="wali_nama"
            autoComplete="off"
            defaultValue={awal?.wali?.nama}
            galat={galatKolom(galat, 'wali_nama')}
          />
          <Kolom
            label="Nomor HP orang tua atau wali"
            name="wali_nomor_hp"
            inputMode="tel"
            autoComplete="off"
            defaultValue={awal?.wali?.nomor_hp}
            galat={galatKolom(galat, 'wali_nomor_hp')}
          />
        </div>
      )}
    </>
  );
}

export function bacaPenghuni(f: HTMLFormElement) {
  const d = isian(f, 'nama', 'nomor_hp', 'anak', 'wali_nama', 'wali_nomor_hp');
  return {
    nama: d.nama,
    nomor_hp: d.nomor_hp,
    wali: d.anak ? { nama: d.wali_nama, nomor_hp: d.wali_nomor_hp } : null,
  };
}
