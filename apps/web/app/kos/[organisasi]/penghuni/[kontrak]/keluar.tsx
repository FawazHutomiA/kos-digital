'use client';

import { useRef, useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { akhiriKontrak, type Kondisi, type RincianKontrak } from '@/lib/api';
import { bacaRupiah, NAMA_BARANG, rupiah } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useKamar, useUbah } from '@/lib/kos';
import { useKos } from '../../kerangka';

type Periksa = { kondisi: Kondisi; biaya: string };
type Potongan = { id: number; keterangan: string; jumlah: string };

const BAIK: Periksa = { kondisi: 'baik', biaya: '' };
const biayaBarang = (p: Periksa) => (p.kondisi === 'baik' || p.biaya.trim() === '' ? 0 : bacaRupiah(p.biaya));

/** Pemeriksaan barang dan hitungan uang jaminan. Setelah disimpan kontraknya selesai. */
export function Keluar({ kontrak: k, onTutup }: { kontrak: RincianKontrak; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const kamar = useKamar(organisasi, k.kamar);
  const [periksa, setPeriksa] = useState<Record<string, Periksa>>({});
  const [potongan, setPotongan] = useState<Potongan[]>([]);
  const nomor = useRef(0);
  const barang = kamar.data?.barang.filter((b) => b.dilepas === null) ?? [];
  const hasil = (id: string) => periksa[id] ?? BAIK;
  const ubah = useUbah(
    organisasi,
    (f) => {
      const body = {
        tanggal: isian(f, 'tanggal').tanggal,
        pemeriksaan: barang.map((b) => ({
          barang: b.id,
          kondisi: hasil(b.id).kondisi,
          biaya: biayaBarang(hasil(b.id)),
        })),
        potongan: potongan.map((p) => ({ keterangan: p.keterangan, jumlah: bacaRupiah(p.jumlah) })),
      };
      return akhiriKontrak({ ...api, path: { organisasi, kontrak: k.id }, body });
    },
    onTutup,
  );
  if (kamar.error) return <PesanGalat>{pesanGalat(kamar.error)}</PesanGalat>;
  if (!kamar.data) return <Memuat teks="Memuat barang di kamar" />;

  const jaminan = k.jaminan ?? 0;
  const jumlah = [...barang.map((b) => biayaBarang(hasil(b.id))), ...potongan.map((p) => bacaRupiah(p.jumlah))].reduce(
    (n, x) => n + Math.max(0, x),
    0,
  );
  const galat = galatKolom(ubah.error, 'biaya') ?? galatKolom(ubah.error, 'potongan');
  return (
    <Formulir judul={`Proses keluar ${k.nama}`} teks="Selesaikan kontrak" bahaya kirim={ubah} onTutup={onTutup}>
      <div className="max-w-xs">
        <Kolom
          type="date"
          label="Hari terakhir tinggal"
          name="tanggal"
          required
          defaultValue={k.hari_ini}
          galat={galatKolom(ubah.error, 'tanggal')}
        />
      </div>
      <h4 className="font-bold">Pemeriksaan barang</h4>
      {barang.length === 0 && <p className="mb-4 text-redam">Kamar ini tidak punya barang.</p>}
      {barang.map((b) => {
        const nama = NAMA_BARANG[b.jenis];
        const p = hasil(b.id);
        const atur = (baru: Partial<Periksa>) => setPeriksa((s) => ({ ...s, [b.id]: { ...p, ...baru } }));
        return (
          <div key={b.id} className="grid gap-x-4 sm:grid-cols-2">
            <Pilihan
              label={nama}
              value={p.kondisi}
              onChange={(e) => atur({ kondisi: e.target.value as Kondisi })}
              className={p.kondisi === 'baik' ? 'sm:col-span-2 sm:max-w-[calc(50%-0.5rem)]' : ''}
            >
              <option value="baik">Baik</option>
              <option value="rusak">Rusak</option>
              <option value="hilang">Hilang</option>
            </Pilihan>
            {p.kondisi !== 'baik' && (
              <Kolom
                label={`Biaya ${nama.toLowerCase()} (rupiah)`}
                inputMode="numeric"
                autoComplete="off"
                value={p.biaya}
                onChange={(e) => atur({ biaya: e.target.value })}
                bantuan="Dipotong dari jaminan. Boleh kosong."
              />
            )}
          </div>
        );
      })}
      <h4 className="font-bold">Potongan lain</h4>
      <p className="mb-3 text-redam">Misalnya sewa yang belum dibayar.</p>
      {potongan.map((p, i) => {
        const atur = (baru: Partial<Potongan>) =>
          setPotongan((s) => s.map((x) => (x.id === p.id ? { ...x, ...baru } : x)));
        return (
          <fieldset key={p.id} className="grid items-start gap-x-4 sm:grid-cols-[1fr_1fr_auto]">
            <legend className="sr-only">Potongan {i + 1}</legend>
            <Kolom
              label="Keterangan"
              autoComplete="off"
              value={p.keterangan}
              onChange={(e) => atur({ keterangan: e.target.value })}
            />
            <Kolom
              label="Jumlah (rupiah)"
              inputMode="numeric"
              autoComplete="off"
              value={p.jumlah}
              onChange={(e) => atur({ jumlah: e.target.value })}
            />
            <Tombol className="mb-4 sm:mt-[1.65rem]" onClick={() => setPotongan((s) => s.filter((x) => x.id !== p.id))}>
              Hapus
            </Tombol>
          </fieldset>
        );
      })}
      <Tombol
        disabled={potongan.length >= 20}
        onClick={() => setPotongan((s) => [...s, { id: nomor.current++, keterangan: '', jumlah: '' }])}
      >
        Tambah potongan
      </Tombol>
      <dl aria-live="polite" className="my-5 grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 rounded-lg bg-latar px-4 py-3">
        <dt>Uang jaminan</dt>
        <dd className="text-right">{rupiah(jaminan)}</dd>
        <dt>Jumlah potongan</dt>
        <dd className="text-right">{rupiah(jumlah)}</dd>
        <dt className="font-bold">{jumlah > jaminan ? 'Masih harus dibayar penghuni' : 'Dikembalikan ke penghuni'}</dt>
        <dd className="text-right font-bold">{rupiah(Math.abs(jaminan - jumlah))}</dd>
      </dl>
      {galat && (
        <div className="mb-4">
          <PesanGalat>{galat}</PesanGalat>
        </div>
      )}
      <p className="mb-4 text-redam">
        Setelah disimpan, kamarnya kosong dan hasil pemeriksaan ini tidak bisa diubah lagi.
      </p>
    </Formulir>
  );
}
