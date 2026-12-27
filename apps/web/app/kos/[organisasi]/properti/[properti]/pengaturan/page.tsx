'use client';

import { useMutation } from '@tanstack/react-query';
import { Kolom, KolomTeks, Pilihan } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { PilihZona } from '@/komponen/pilih-zona';
import { Tombol } from '@/komponen/tombol';
import {
  type AturanTagihan,
  aturHargaBarang,
  aturPengingat,
  aturProperti,
  aturTagihan,
  type HargaBarang,
  type Jenis,
  type Pengingat,
  type ZonaWaktu,
} from '@/lib/api';
import { bacaBulat, bacaRupiah, isianHarga, NAMA_BARANG, SEMUA_BARANG } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';

export default function PengaturanHalaman() {
  const p = usePropertiIni();
  return (
    <div className="grid gap-10">
      <DataProperti />
      {p.aturan_tagihan && <Tagihan aturan={p.aturan_tagihan} />}
      {p.pengingat && <JadwalPengingat pengingat={p.pengingat} />}
      {p.harga_barang && <HargaBaru harga={p.harga_barang} />}
    </div>
  );
}

function DataProperti() {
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

function Tagihan({ aturan: a }: { aturan: AturanTagihan }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const d = isian(f, 'tenggang', 'denda', 'maks', 'cara_bayar');
      const body = {
        tenggang_hari: bacaBulat(d.tenggang),
        denda_per_hari: bacaRupiah(d.denda),
        denda_maks: bacaRupiah(d.maks),
        cara_bayar: d.cara_bayar,
      };
      return aturTagihan({ ...api, path: { organisasi, properti: p.id }, body });
    },
    onSuccess: segarkan,
  });
  const umum = galatUmum(kirim.error);
  const galat = (kolom: string) => galatKolom(kirim.error, kolom);
  return (
    <form
      noValidate
      aria-label="Tagihan"
      className="max-w-lg"
      onChange={kirim.isSuccess ? kirim.reset : undefined}
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h3 className="mb-3 font-bold text-lg">Tagihan</h3>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <KolomTeks
        label="Cara bayar"
        name="cara_bayar"
        defaultValue={a.cara_bayar}
        bantuan="Misalnya nama bank, nomor rekening, dan nama pemiliknya. Terlihat oleh penghuni."
        galat={galat('cara_bayar')}
      />
      <Kolom
        label="Tenggang sebelum denda (hari)"
        name="tenggang"
        inputMode="numeric"
        autoComplete="off"
        defaultValue={a.tenggang_hari}
        bantuan="Dihitung setelah jatuh tempo"
        galat={galat('tenggang_hari')}
      />
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          label="Denda per hari (rupiah)"
          name="denda"
          inputMode="numeric"
          autoComplete="off"
          defaultValue={isianHarga(a.denda_per_hari)}
          bantuan="Isi 0 bila tanpa denda"
          galat={galat('denda_per_hari')}
        />
        <Kolom
          label="Denda paling banyak (rupiah)"
          name="maks"
          inputMode="numeric"
          autoComplete="off"
          defaultValue={isianHarga(a.denda_maks)}
          bantuan="Untuk setiap tagihan"
          galat={galat('denda_maks')}
        />
      </div>
      <p className="mb-4 text-redam">Denda baru hanya berlaku untuk tagihan yang terbit setelah disimpan.</p>
      <div className="flex flex-wrap items-center gap-4">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan aturan tagihan
        </Tombol>
        <p role="status" className="font-semibold text-lunas">
          {kirim.isSuccess && 'Tersimpan'}
        </p>
      </div>
    </form>
  );
}

const HARI: [number, string][] = [
  [-14, '14 hari sebelum'],
  [-7, '7 hari sebelum'],
  [-3, '3 hari sebelum'],
  [-1, '1 hari sebelum'],
  [0, 'Hari jatuh tempo'],
  [1, '1 hari sesudah'],
  [3, '3 hari sesudah'],
  [7, '7 hari sesudah'],
  [14, '14 hari sesudah'],
];

const JAM = Array.from({ length: 15 }, (_, i) => i + 6);

function JadwalPengingat({ pengingat }: { pengingat: Pengingat }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const body = { hari: new FormData(f).getAll('hari').map(Number), jam: Number(isian(f, 'jam').jam) };
      return aturPengingat({ ...api, path: { organisasi, properti: p.id }, body });
    },
    onSuccess: segarkan,
  });
  const galat = galatUmum(kirim.error) ?? galatKolom(kirim.error, 'hari');
  return (
    <form
      noValidate
      aria-label="Pengingat tagihan"
      className="max-w-lg"
      onChange={kirim.isSuccess ? kirim.reset : undefined}
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h3 className="mb-1 font-bold text-lg">Pengingat tagihan</h3>
      <p className="mb-3 text-redam">
        Dikirim ke penghuni yang tagihannya belum lunas dan sudah punya akun. Tidak dikirim selama bukti pembayarannya
        menunggu pengesahan Anda.
      </p>
      {galat && <PesanGalat>{galat}</PesanGalat>}
      <fieldset className="mb-4">
        <legend className="font-semibold">Hari pengingat</legend>
        <div className="grid gap-x-4 sm:grid-cols-2">
          {HARI.map(([hari, teks]) => (
            <label key={hari} className="flex min-h-11 items-center gap-3">
              <input
                type="checkbox"
                name="hari"
                value={hari}
                defaultChecked={pengingat.hari.includes(hari)}
                className="size-5"
              />
              {teks}
            </label>
          ))}
        </div>
      </fieldset>
      <Pilihan
        label="Jam pengingat"
        name="jam"
        defaultValue={pengingat.jam}
        bantuan="Waktu di lokasi kos. Bisa terlambat sampai 30 menit."
        galat={galatKolom(kirim.error, 'jam')}
      >
        {JAM.map((j) => (
          <option key={j} value={j}>
            {String(j).padStart(2, '0')}.00
          </option>
        ))}
      </Pilihan>
      <div className="flex flex-wrap items-center gap-4">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan pengingat
        </Tombol>
        <p role="status" className="font-semibold text-lunas">
          {kirim.isSuccess && 'Tersimpan'}
        </p>
      </div>
    </form>
  );
}

/** Dasar saran ganti. Barang tanpa harga tidak pernah disarankan. */
function HargaBaru({ harga }: { harga: HargaBarang[] }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const harganya = (j: Jenis) => harga.find((h) => h.jenis === j)?.harga;
  const jenis = SEMUA_BARANG.filter((j) => harganya(j) || p.tipe.some((t) => t.barang.includes(j)));
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const isi = isian(f, ...jenis);
      const body = jenis.filter((j) => isi[j].trim()).map((j) => ({ jenis: j, harga: bacaRupiah(isi[j]) }));
      return aturHargaBarang({ ...api, path: { organisasi, properti: p.id }, body });
    },
    onSuccess: segarkan,
  });
  const umum = galatUmum(kirim.error);
  if (jenis.length === 0) return null;
  return (
    <form
      noValidate
      aria-label="Harga barang baru"
      className="max-w-lg"
      onChange={kirim.isSuccess ? kirim.reset : undefined}
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h3 className="mb-1 font-bold text-lg">Harga barang baru</h3>
      <p className="mb-3 text-redam">
        Dipakai untuk menyarankan kapan barang lebih baik diganti daripada diservis lagi. Kosongkan bila tidak perlu.
      </p>
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <div className="grid gap-x-4 sm:grid-cols-2">
        {jenis.map((j) => (
          <Kolom
            key={j}
            label={`${NAMA_BARANG[j]} (rupiah)`}
            name={j}
            inputMode="numeric"
            autoComplete="off"
            defaultValue={isianHarga(harganya(j))}
            galat={galatKolom(kirim.error, j)}
          />
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-4">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan harga barang
        </Tombol>
        <p role="status" className="font-semibold text-lunas">
          {kirim.isSuccess && 'Tersimpan'}
        </p>
      </div>
    </form>
  );
}
