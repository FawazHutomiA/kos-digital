'use client';

import { useId, useState } from 'react';
import { Kolom } from '@/komponen/kolom';
import { bacaRupiah, isianHarga, rupiah } from '@/lib/bangunan';
import type { KamarDenah } from '@/lib/denah';
import { isiSusunan, SUSUNAN, type Susunan, simulasiSewa, tata } from '@/lib/tata';

const PILIHAN = Object.keys(SUSUNAN) as Susunan[];
const SALAH = 'Isi angka dalam rupiah, misalnya 1.500.000.';

/** Coba-coba sebelum kamar ditawarkan. Tidak ada yang disimpan. */
export function Simulasi({
  kamar: k,
  harga: hargaSekarang,
  susunan,
  onSusunan,
}: {
  kamar: KamarDenah;
  harga: number;
  susunan: Susunan;
  onSusunan: (s: Susunan) => void;
}) {
  const id = useId();
  const awal = SUSUNAN[susunan];
  const [harga, setHarga] = useState(isianHarga(hargaSekarang + awal.tambahSewa));
  const [modal, setModal] = useState(isianHarga(awal.modal));
  const [bulan, setBulan] = useState(10);
  const [h, m] = [bacaRupiah(harga), bacaRupiah(modal)];
  const hasil = h >= 0 && m >= 0 ? simulasiSewa(h, bulan, m) : null;
  const muat = (s: Susunan) => s === 'tipe' || tata(k.lebar, k.panjang, isiSusunan(k.barang, s)).tidakMuat.length === 0;
  return (
    <section aria-label="Simulasi" className="rounded-xl border border-garis bg-kertas p-4">
      <h4 className="font-bold">Coba susunan dan harga</h4>
      <p className="mb-3 text-[13px] text-redam">
        Hanya simulasi, tidak ada yang disimpan. Modal dan tambahan sewa adalah angka contoh, silakan diganti.
      </p>
      <fieldset className="mb-3">
        <legend className="font-semibold">Susunan perabot</legend>
        {PILIHAN.map((s) => (
          <label key={s} className="flex min-h-11 items-center gap-3 has-disabled:text-redam">
            <input
              type="radio"
              name={`${id}-susunan`}
              checked={s === susunan}
              disabled={!muat(s)}
              onChange={() => {
                onSusunan(s);
                setHarga(isianHarga(hargaSekarang + SUSUNAN[s].tambahSewa));
                setModal(isianHarga(SUSUNAN[s].modal));
              }}
              className="size-5 accent-aksen"
            />
            {SUSUNAN[s].nama}
            {!muat(s) && ' (tidak muat)'}
          </label>
        ))}
      </fieldset>
      <Kolom
        label="Sewa per bulan (rupiah)"
        inputMode="numeric"
        autoComplete="off"
        value={harga}
        onChange={(e) => setHarga(e.target.value)}
        bantuan={h < 0 ? SALAH : `Harga sekarang ${rupiah(hargaSekarang)}.`}
      />
      <Kolom
        label="Modal perabot (rupiah)"
        inputMode="numeric"
        autoComplete="off"
        value={modal}
        onChange={(e) => setModal(e.target.value)}
        bantuan={m < 0 ? SALAH : undefined}
      />
      <label htmlFor={`${id}-bulan`} className="font-semibold">
        Terisi {bulan} bulan dalam setahun
      </label>
      <input
        id={`${id}-bulan`}
        type="range"
        min={1}
        max={12}
        value={bulan}
        onChange={(e) => setBulan(Number(e.target.value))}
        className="block min-h-11 w-full accent-aksen"
      />
      {hasil && (
        <dl aria-live="polite" className="mt-2 grid grid-cols-[1fr_auto] gap-x-4 gap-y-1">
          <dt>Pendapatan setahun</dt>
          <dd className="text-right">{rupiah(hasil.tahunan)}</dd>
          <dt>Modal perabot</dt>
          <dd className="text-right">{rupiah(m)}</dd>
          <dt className="font-bold">Sisa setelah modal</dt>
          <dd className="text-right font-bold">{rupiah(hasil.bersih)}</dd>
        </dl>
      )}
    </section>
  );
}
