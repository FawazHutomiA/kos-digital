'use client';

import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Kolom } from '@/komponen/kolom';
import { catatServis, type Pengeluaran } from '@/lib/api';
import { bacaRupiah, rupiah, tanggal } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom } from '@/lib/klien';
import { useUbah } from '@/lib/kos';
import { useUnggahProperti } from '@/lib/unggah';
import { useKos } from '../kerangka';

export function TautanNota({ pengeluaran: p }: { pengeluaran: Pengeluaran }) {
  const { id: organisasi } = useKos();
  if (!p.ada_nota) return null;
  return (
    <a
      href={`/api/v1/organisasi/${organisasi}/pengeluaran/${p.id}/nota`}
      target="_blank"
      rel="noreferrer"
      className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
    >
      Lihat nota
    </a>
  );
}

export function DaftarServis({ servis }: { servis: Pengeluaran[] }) {
  return (
    <ul aria-label="Servis" className="divide-y divide-garis">
      {servis.map((s) => (
        <li key={s.id} className="flex flex-wrap items-center justify-between gap-x-4 py-2">
          <span className="min-w-0">
            <span className="block break-words">{s.catatan}</span>
            <span className="block text-redam">
              {tanggal(s.tanggal)}, {s.jumlah === 0 ? 'gratis' : rupiah(s.jumlah)}
            </span>
          </span>
          <TautanNota pengeluaran={s} />
        </li>
      ))}
    </ul>
  );
}

/** Biayanya langsung masuk pengeluaran, jadi tidak dicatat dua kali. */
export function FormulirServis({
  judul,
  properti,
  barang,
  keluhan = null,
  hariIni,
  bisaUnggah,
  onTutup,
}: {
  judul: string;
  properti: string;
  barang: string;
  keluhan?: string | null;
  hariIni: string;
  bisaUnggah: boolean;
  onTutup: () => void;
}) {
  const { id: organisasi, peran } = useKos();
  const [kunci] = useState(() => crypto.randomUUID());
  const unggah = useUnggahProperti(organisasi, properti);
  const ubah = useUbah(
    organisasi,
    async (f) => {
      const { catatan, jumlah, tanggal } = isian(f, 'catatan', 'jumlah', 'tanggal');
      const [berkas = null] = await unggah(f, 'berkas');
      const body = { kunci, catatan, jumlah: bacaRupiah(jumlah), tanggal, berkas, keluhan };
      return catatServis({ ...api, path: { organisasi, barang }, body });
    },
    onTutup,
  );
  const galat = (kolom: string) => galatKolom(ubah.error, kolom);
  return (
    <Formulir judul={judul} kirim={ubah} onTutup={onTutup}>
      <Kolom
        label="Yang dikerjakan"
        name="catatan"
        autoComplete="off"
        maxLength={200}
        bantuan="Contoh: cuci AC dan isi freon"
        galat={galat('catatan')}
      />
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          label="Biaya (rupiah)"
          name="jumlah"
          inputMode="numeric"
          autoComplete="off"
          bantuan="Isi 0 bila gratis. Otomatis masuk pengeluaran."
          galat={galat('jumlah')}
        />
        <Kolom
          type="date"
          label="Tanggal servis"
          name="tanggal"
          required
          max={hariIni}
          defaultValue={hariIni}
          galat={galat('tanggal')}
        />
      </div>
      {bisaUnggah && (
        <Kolom
          type="file"
          label={peran === 'penjaga' ? 'Foto nota' : 'Foto nota (boleh kosong)'}
          name="berkas"
          accept="image/*,application/pdf"
          className="[&_input]:py-2"
          bantuan={peran === 'penjaga' ? 'Wajib bila ada biayanya.' : undefined}
          galat={galat('berkas')}
        />
      )}
    </Formulir>
  );
}
