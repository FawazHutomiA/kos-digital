'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useState } from 'react';
import { DaftarKontrak } from '@/komponen/daftar-kontrak';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { PilihLantai, PilihTipe } from '@/komponen/pilih-letak';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { arsipkanKamar, aturBarang, aturKamar, type Barang, gantiBarang, type RincianKamar } from '@/lib/api';
import { bacaBulat, bacaRupiah, isianHarga, meter, NAMA_BARANG, rupiah, tanggal, umur } from '@/lib/bangunan';
import { alamatPilihan } from '@/lib/denah';
import { isian } from '@/lib/isian';
import { api, galatKolom, galatUmum, pesanGalat } from '@/lib/klien';
import { menempati } from '@/lib/kontrak';
import { useDaftarKeluhan, useDaftarKontrak, useKamar, useSegarkan } from '@/lib/kos';
import { alamatLapor, DaftarKeluhan } from '../../../../keluhan/daftar';
import { DaftarServis, FormulirServis } from '../../../../keluhan/servis';
import { useKos } from '../../../../kerangka';
import { usePropertiIni } from '../../kerangka-properti';

export default function RincianHalaman() {
  const kos = useKos();
  const p = usePropertiIni();
  const { kamar } = useParams<{ kamar: string }>();
  const { data, error } = useKamar(kos.id, kamar);
  return (
    <>
      <Link
        href={`/kos/${kos.id}/properti/${p.id}`}
        className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
      >
        Semua kamar {p.nama}
      </Link>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat kamar" />}
      {data && <Rincian kamar={data} owner={kos.peran === 'owner'} />}
    </>
  );
}

function Rincian({ kamar: k, owner }: { kamar: RincianKamar; owner: boolean }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const [ubah, setUbah] = useState(false);
  const segarkan = useSegarkan(organisasi);
  const arsip = useMutation({
    mutationFn: (diarsipkan: boolean) =>
      arsipkanKamar({ ...api, path: { organisasi, kamar: k.id }, body: { diarsipkan } }),
    onSuccess: segarkan,
  });
  const bisaUbah = owner && !k.diarsipkan;
  const terpasang = k.barang.filter((b) => b.dilepas === null);
  const dilepas = k.barang.filter((b) => b.dilepas !== null);
  return (
    <div className="grid gap-8">
      <div className="grid gap-4">
        <div>
          <h2 className="font-bold text-xl">Kamar {k.nomor}</h2>
          <p>
            Lantai {k.lantai} · {k.tipe.nama} · {meter(k.tipe.lebar_cm)} × {meter(k.tipe.panjang_cm)} m
          </p>
          {k.harga !== null && (
            <p>
              {rupiah(k.harga)} per bulan{k.harga_khusus !== null && ', harga khusus kamar ini'}
            </p>
          )}
        </div>
        {!k.diarsipkan && (
          <Link
            href={`/kos/${organisasi}/properti/${p.id}/bangunan${alamatPilihan({ kamar: k.id })}`}
            className={`${kelasTombol()} justify-self-start`}
          >
            Lihat di bangunan 3D
          </Link>
        )}
        {k.diarsipkan && (
          <p className="rounded-lg bg-kosong-muda px-4 py-3">
            Kamar ini diarsipkan. Datanya tersimpan, tetapi kamarnya tidak dihitung dan tidak bisa diubah.
          </p>
        )}
        {arsip.error && <PesanGalat>{pesanGalat(arsip.error)}</PesanGalat>}
        {owner && !ubah && (
          <div className="flex flex-wrap gap-3">
            {bisaUbah && <Tombol onClick={() => setUbah(true)}>Ubah kamar</Tombol>}
            <Tombol sibuk={arsip.isPending} onClick={() => arsip.mutate(!k.diarsipkan)}>
              {k.diarsipkan ? 'Pulihkan kamar' : 'Arsipkan kamar'}
            </Tombol>
          </div>
        )}
        {ubah && <FormulirKamar kamar={k} onTutup={() => setUbah(false)} />}
      </div>

      {!k.diarsipkan && <Penghuni kamar={k.id} />}
      {!k.diarsipkan && <Keluhan kamar={k.id} />}

      <section aria-label="Barang">
        <h3 className="mb-3 font-bold text-lg">Barang</h3>
        {terpasang.length === 0 ? (
          <Kosong judul="Tidak ada barang">Daftar barang mengikuti tipe kamarnya.</Kosong>
        ) : (
          <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
            {terpasang.map((b) => (
              <BarangTerpasang key={b.id} barang={b} kamar={k} bisaUbah={bisaUbah} />
            ))}
          </ul>
        )}
      </section>

      {dilepas.length > 0 && (
        <section aria-label="Riwayat barang">
          <h3 className="mb-3 font-bold text-lg">Pernah dipasang</h3>
          <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
            {dilepas.map((b) => (
              <li key={b.id} className="py-3">
                <p className="font-semibold">{NAMA_BARANG[b.jenis]}</p>
                <p className="text-redam">
                  {b.dipasang ? `Dipasang ${tanggal(b.dipasang)}` : 'Tanggal pasang tidak tercatat'}
                  {b.dilepas && `, dilepas ${tanggal(b.dilepas)}`}
                </p>
                <Perawatan barang={b} />
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

/** Keluhan kamar ini yang belum selesai. */
function Keluhan({ kamar }: { kamar: string }) {
  const kos = useKos();
  const p = usePropertiIni();
  const { data, error } = useDaftarKeluhan(kos.id);
  const terbuka = data?.keluhan.filter((q) => q.kamar === kamar && q.status !== 'selesai') ?? [];
  return (
    <section aria-label="Keluhan" className="grid gap-3">
      <h3 className="font-bold text-lg">Keluhan</h3>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {data && terbuka.length === 0 && <p>Tidak ada keluhan yang terbuka.</p>}
      {terbuka.length > 0 && <DaftarKeluhan organisasi={kos.id} keluhan={terbuka} />}
      <Link href={alamatLapor(kos, p.id, kamar)} className={`${kelasTombol()} justify-self-start`}>
        Laporkan masalah
      </Link>
    </section>
  );
}

/** Yang tinggal, yang diusulkan, dan yang pernah tinggal di kamar ini. */
function Penghuni({ kamar }: { kamar: string }) {
  const { id: organisasi, peran } = useKos();
  const p = usePropertiIni();
  const { data, error } = useDaftarKontrak(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat penghuni" />;
  const semua = data.filter((k) => k.kamar === kamar && k.tahap !== 'batal');
  const sekarang = semua.filter((k) => k.tahap !== 'selesai');
  const lama = semua.filter((k) => k.tahap === 'selesai');
  const daftar = (kontrak: typeof semua) => (
    <DaftarKontrak organisasi={organisasi} kontrak={kontrak} namaProperti={() => undefined} />
  );
  const terisi = sekarang.some((k) => menempati(k.tahap));
  // Selagi kamarnya terisi, penghuni berikutnya hanya bisa diusulkan oleh penjaga.
  const bisaMasuk = !terisi || peran === 'penjaga';
  return (
    <section aria-label="Penghuni" className="grid gap-3">
      <h3 className="font-bold text-lg">Penghuni</h3>
      {sekarang.length > 0 ? daftar(sekarang) : <p>Kamar ini kosong.</p>}
      {bisaMasuk && (
        <Link
          href={`/kos/${organisasi}/properti/${p.id}/kamar/${kamar}/masuk`}
          className={`${kelasTombol(terisi ? 'biasa' : 'utama')} justify-self-start`}
        >
          {peran === 'owner' ? 'Masukkan penghuni' : 'Usulkan penghuni'}
        </Link>
      )}
      {lama.length > 0 && (
        <details>
          <summary className="flex min-h-11 cursor-pointer items-center font-semibold text-redam">
            Pernah tinggal ({lama.length})
          </summary>
          <div className="mt-2">{daftar(lama)}</div>
        </details>
      )}
    </section>
  );
}

function FormulirKamar({ kamar: k, onTutup }: { kamar: RincianKamar; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: (f: HTMLFormElement) => {
      const { nomor, lantai, tipe, harga } = isian(f, 'nomor', 'lantai', 'tipe', 'harga');
      const harga_khusus = harga.trim() === '' ? null : bacaRupiah(harga);
      const body = { nomor, lantai: bacaBulat(lantai), tipe, harga_khusus };
      return aturKamar({ ...api, path: { organisasi, kamar: k.id }, body });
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
      className="max-w-lg rounded-xl border border-garis bg-kertas p-5"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          label="Nomor kamar"
          name="nomor"
          autoComplete="off"
          defaultValue={k.nomor}
          galat={galatKolom(kirim.error, 'nomor')}
        />
        <PilihLantai jumlah={p.jumlah_lantai} awal={k.lantai} galat={galatKolom(kirim.error, 'lantai')} />
      </div>
      <PilihTipe
        tipe={p.tipe}
        awal={k.tipe.id}
        bantuan="Bila tipenya diganti, barang yang tidak dipakai lagi pindah ke riwayat kamar."
      />
      <Kolom
        label="Harga khusus (rupiah, boleh kosong)"
        name="harga"
        inputMode="numeric"
        autoComplete="off"
        defaultValue={isianHarga(k.harga_khusus)}
        bantuan="Kosongkan untuk mengikuti harga tipe."
        galat={galatKolom(kirim.error, 'harga_khusus')}
      />
      <div className="flex flex-wrap gap-3">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan
        </Tombol>
        <Tombol onClick={onTutup}>Batal</Tombol>
      </div>
    </form>
  );
}

/** Servis sebuah barang, termasuk barang yang sudah dilepas. */
function Perawatan({ barang: b }: { barang: Barang }) {
  const servis = b.perawatan?.servis ?? [];
  if (servis.length === 0) return null;
  return (
    <details>
      <summary className="flex min-h-11 cursor-pointer items-center font-semibold text-redam">
        Riwayat servis ({servis.length})
      </summary>
      <DaftarServis servis={servis} />
    </details>
  );
}

function BarangTerpasang({
  barang: b,
  kamar: k,
  bisaUbah,
}: {
  barang: Barang;
  kamar: RincianKamar;
  bisaUbah: boolean;
}) {
  const p = usePropertiIni();
  const [buka, setBuka] = useState<'tanggal' | 'ganti' | 'servis' | null>(null);
  const nama = NAMA_BARANG[b.jenis];
  return (
    <li aria-label={nama} className="py-3">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <div>
          <p className="font-semibold">{nama}</p>
          <p className="text-redam">
            {b.dipasang
              ? `Dipasang ${tanggal(b.dipasang)}, umur ${umur(b.dipasang, k.hari_ini)}`
              : 'Tanggal pasang belum diisi'}
          </p>
          {b.perawatan && b.perawatan.kali_setahun > 0 && (
            <p>
              {b.perawatan.kali_setahun} kali servis setahun terakhir, {rupiah(b.perawatan.biaya_setahun)}
            </p>
          )}
          {b.perawatan?.saran_ganti && <Lencana ragam="ganti" />}
        </div>
        {!k.diarsipkan && !buka && (
          <div className="flex flex-wrap gap-3">
            <Tombol onClick={() => setBuka('servis')}>Catat servis</Tombol>
            {bisaUbah && (
              <>
                <Tombol onClick={() => setBuka('tanggal')}>{b.dipasang ? 'Ubah tanggal' : 'Isi tanggal'}</Tombol>
                <Tombol onClick={() => setBuka('ganti')}>Ganti baru</Tombol>
              </>
            )}
          </div>
        )}
      </div>
      <Perawatan barang={b} />
      {buka === 'servis' && (
        <div className="mt-3">
          <FormulirServis
            judul={`Servis ${nama}`}
            properti={p.id}
            barang={b.id}
            hariIni={k.hari_ini}
            bisaUnggah={k.bisa_unggah}
            onTutup={() => setBuka(null)}
          />
        </div>
      )}
      {(buka === 'tanggal' || buka === 'ganti') && (
        <FormulirBarang barang={b} hariIni={k.hari_ini} ganti={buka === 'ganti'} onTutup={() => setBuka(null)} />
      )}
    </li>
  );
}

function FormulirBarang({
  barang: b,
  hariIni,
  ganti,
  onTutup,
}: {
  barang: Barang;
  hariIni: string;
  ganti: boolean;
  onTutup: () => void;
}) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi, barang: b.id };
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => {
      const { tanggal } = isian(f, 'tanggal');
      if (ganti) await gantiBarang({ ...api, path, body: { tanggal } });
      else await aturBarang({ ...api, path, body: { dipasang: tanggal || null } });
    },
    onSuccess: async () => {
      await segarkan();
      onTutup();
    },
  });
  const umum = galatUmum(kirim.error);
  // Tanpa noValidate, karena hanya browser yang tahu tanggal yang baru terisi sebagian.
  return (
    <form
      className="mt-3 max-w-xs"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Kolom
        type="date"
        name="tanggal"
        label={ganti ? 'Tanggal diganti' : 'Tanggal dipasang'}
        max={hariIni}
        required={ganti}
        defaultValue={ganti ? hariIni : (b.dipasang ?? '')}
        bantuan={ganti ? 'Barang lama tetap tercatat di riwayat.' : 'Kosongkan bila tidak tahu.'}
        galat={galatKolom(kirim.error, ganti ? 'tanggal' : 'dipasang')}
      />
      <div className="flex flex-wrap gap-3">
        <Tombol type="submit" ragam="utama" sibuk={kirim.isPending}>
          Simpan
        </Tombol>
        <Tombol onClick={onTutup}>Batal</Tombol>
      </div>
    </form>
  );
}
