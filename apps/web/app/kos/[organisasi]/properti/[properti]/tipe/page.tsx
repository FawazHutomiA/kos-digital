'use client';

import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { bacaTipe, IsianTipe } from '@/komponen/isian-tipe';
import { Kolom } from '@/komponen/kolom';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { aturTipe, buatTipe, hapusTipe, type TipeKamar } from '@/lib/api';
import { meter, NAMA_BARANG, rupiah } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum, pesanGalat } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';

export default function TipeHalaman() {
  const p = usePropertiIni();
  const [baru, setBaru] = useState(false);
  return (
    <div className="grid gap-4">
      {p.tipe.length === 0 && !baru && (
        <Kosong judul="Belum ada tipe kamar">
          Tipe menyimpan ukuran, harga, dan daftar barang yang dipakai bersama oleh beberapa kamar.
        </Kosong>
      )}
      {p.tipe.length > 0 && (
        <ul className="grid gap-4">
          {p.tipe.map((t) => (
            <Tipe key={t.id} tipe={t} />
          ))}
        </ul>
      )}
      {baru ? (
        <div className="rounded-xl border border-garis bg-kertas p-5">
          <h3 className="mb-3 font-bold text-lg">Tipe baru</h3>
          <FormulirTipe onTutup={() => setBaru(false)} />
        </div>
      ) : (
        <Tombol className="justify-self-start" onClick={() => setBaru(true)}>
          Tambah tipe kamar
        </Tombol>
      )}
    </div>
  );
}

function Tipe({ tipe: t }: { tipe: TipeKamar }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const [ubah, setUbah] = useState(false);
  const segarkan = useSegarkan(organisasi);
  const hapus = useMutation({
    mutationFn: () => hapusTipe({ ...api, path: { organisasi, tipe: t.id } }),
    onSuccess: segarkan,
  });
  const pemakai = p.kamar.filter((k) => k.tipe === t.id);
  const aktif = pemakai.filter((k) => !k.diarsipkan).length;
  return (
    <li aria-label={t.nama} className="grid gap-4 rounded-xl border border-garis bg-kertas p-5">
      <div>
        <h3 className="font-bold text-lg">{t.nama}</h3>
        <p>
          {meter(t.lebar_cm)} × {meter(t.panjang_cm)} m{t.harga !== null && ` · ${rupiah(t.harga)} per bulan`}
        </p>
        <p className="text-redam">
          {t.barang.length > 0 ? t.barang.map((j) => NAMA_BARANG[j]).join(', ') : 'Tanpa barang'}
        </p>
        <p className="text-redam">{aktif > 0 ? `Dipakai ${aktif} kamar` : 'Belum dipakai kamar aktif'}</p>
      </div>
      {hapus.error && <PesanGalat>{pesanGalat(hapus.error)}</PesanGalat>}
      {ubah ? (
        <FormulirTipe tipe={t} pemakai={aktif} onTutup={() => setUbah(false)} />
      ) : (
        <div className="flex flex-wrap gap-3">
          <Tombol onClick={() => setUbah(true)}>Ubah</Tombol>
          {pemakai.length === 0 && (
            <Konfirmasi
              tombol="Hapus"
              judul={`Hapus tipe ${t.nama}?`}
              sibuk={hapus.isPending}
              onSetuju={() => hapus.mutate()}
            >
              Tipe ini belum pernah dipakai kamar mana pun, jadi tidak ada data kamar yang ikut hilang.
            </Konfirmasi>
          )}
        </div>
      )}
    </li>
  );
}

function FormulirTipe({ tipe, pemakai = 0, onTutup }: { tipe?: TipeKamar; pemakai?: number; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const { id: properti } = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => {
      const body = { ...isian(f, 'nama'), ...bacaTipe(f) };
      if (tipe) await aturTipe({ ...api, path: { organisasi, tipe: tipe.id }, body });
      else await buatTipe({ ...api, path: { organisasi, properti }, body });
    },
    onSuccess: async () => {
      await segarkan();
      onTutup();
    },
  });
  const umum = galatUmum(kirim.error);
  return (
    <form
      noValidate
      className="max-w-lg"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom
        label="Nama tipe"
        name="nama"
        autoComplete="off"
        defaultValue={tipe?.nama}
        bantuan="Contoh: Standar, atau AC kamar mandi dalam"
        galat={galatKolom(kirim.error, 'nama')}
      />
      <IsianTipe awal={tipe} galat={kirim.error} />
      {pemakai > 0 && (
        <p className="mt-3 rounded-lg bg-aksen-muda px-4 py-3">
          Perubahan berlaku untuk {pemakai} kamar. Barang yang dihilangkan dari daftar dicatat sebagai dilepas hari ini,
          dan riwayatnya tetap tersimpan.
        </p>
      )}
      <div className="mt-4 flex flex-wrap gap-3">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan
        </Tombol>
        <Tombol onClick={onTutup}>Batal</Tombol>
      </div>
    </form>
  );
}
