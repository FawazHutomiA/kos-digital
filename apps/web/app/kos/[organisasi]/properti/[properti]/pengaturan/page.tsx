'use client';

import { useMutation } from '@tanstack/react-query';
import { Kolom } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { PilihZona } from '@/komponen/pilih-zona';
import { Tombol } from '@/komponen/tombol';
import { aturProperti, type ZonaWaktu } from '@/lib/api';
import { bacaBulat } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';

export default function PengaturanHalaman() {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const { nama, zona, lantai } = isian(f, 'nama', 'zona', 'lantai');
      const body = { nama, zona_waktu: zona as ZonaWaktu, jumlah_lantai: bacaBulat(lantai) };
      return aturProperti({ ...api, path: { organisasi, properti: p.id }, body });
    },
    onSuccess: segarkan,
  });
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      className="max-w-lg"
      onChange={kirim.isSuccess ? kirim.reset : undefined}
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom label="Nama properti" name="nama" defaultValue={p.nama} galat={galatKolom(kirim.error, 'nama')} />
      <PilihZona awal={p.zona_waktu} />
      <Kolom
        label="Jumlah lantai"
        name="lantai"
        inputMode="numeric"
        autoComplete="off"
        defaultValue={p.jumlah_lantai}
        bantuan="Paling banyak 6"
        galat={galatKolom(kirim.error, 'jumlah_lantai')}
      />
      <div className="flex flex-wrap items-center gap-4">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan
        </Tombol>
        <p role="status" className="font-semibold text-lunas">
          {kirim.isSuccess && 'Tersimpan'}
        </p>
      </div>
    </form>
  );
}
