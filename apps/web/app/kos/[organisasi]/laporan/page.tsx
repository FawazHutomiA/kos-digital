'use client';

import Link from 'next/link';
import { useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { KepalaBaris, Sel, Tabel } from '@/komponen/tabel';
import { Tombol } from '@/komponen/tombol';
import type { Laporan } from '@/lib/api';
import { NAMA_BARANG, NAMA_KATEGORI, namaBulan, rupiah, tanggal } from '@/lib/bangunan';
import { kodeGalat, pesanGalat } from '@/lib/klien';
import { tambahBulan } from '@/lib/kontrak';
import { useLaporan } from '@/lib/kos';
import { useKos } from '../kerangka';

export default function LaporanHalaman() {
  const { id: organisasi } = useKos();
  const [bulan, setBulan] = useState<string>();
  const { data, error } = useLaporan(organisasi, bulan);
  if (kodeGalat(error) === 'batas_paket') {
    return (
      <Kosong judul="Laporan ada di paket Dasar dan Pro">
        Pemasukan, pengeluaran, laba, dan tunggakan setiap bulan terhitung sendiri.{' '}
        <TautanPaket>Lihat pilihan paket</TautanPaket>
      </Kosong>
    );
  }
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Menghitung laporan" />;
  if (data.properti.length === 0) {
    return (
      <Kosong judul="Belum ada yang bisa dilaporkan">
        Laporan terisi sendiri dari kamar, pembayaran, dan pengeluaran.{' '}
        <Link href={`/kos/${organisasi}/properti/baru`} className="font-semibold text-aksen underline">
          Tambah properti dulu
        </Link>
      </Kosong>
    );
  }
  const geser = (n: number) => setBulan(tambahBulan(`${data.bulan}-01`, n).slice(0, 7));
  return (
    <div className="grid gap-8">
      <div className="grid gap-4">
        <h2 className="font-bold text-xl">{namaBulan(data.bulan)}</h2>
        <div className="flex flex-wrap gap-3">
          <Tombol onClick={() => geser(-1)}>Bulan sebelumnya</Tombol>
          <Tombol disabled={data.bulan >= data.hari_ini.slice(0, 7)} onClick={() => geser(1)}>
            Bulan berikutnya
          </Tombol>
        </div>
        <Ringkasan laporan={data} />
      </div>
      {data.lengkap && data.properti.length > 1 && <Perbandingan laporan={data} />}
      {data.lengkap && <Tren laporan={data} />}
      <Pengeluaran laporan={data} />
      <Tunggakan laporan={data} />
      {data.lengkap ? (
        <>
          <BarangBoros laporan={data} />
          <Unduhan bulan={data.bulan} />
        </>
      ) : (
        <p>
          Paket Pro menambah tren enam bulan, perbandingan properti, barang paling boros, dan unduhan CSV.{' '}
          <TautanPaket>Lihat pilihan paket</TautanPaket>
        </p>
      )}
    </div>
  );
}

function TautanPaket({ children }: { children: React.ReactNode }) {
  const { id: organisasi } = useKos();
  return (
    <Link href={`/kos/${organisasi}/langganan`} className="font-semibold text-aksen underline">
      {children}
    </Link>
  );
}

function Bagian({ judul, ket, children }: { judul: string; ket?: string; children: React.ReactNode }) {
  return (
    <section aria-label={judul} className="grid min-w-0 gap-3">
      <div>
        <h3 className="font-bold text-lg">{judul}</h3>
        {ket && <p className="text-redam">{ket}</p>}
      </div>
      {children}
    </section>
  );
}

const persen = (bagian: number, semua: number) => (semua === 0 ? 0 : Math.round((bagian / semua) * 100));

function Ringkasan({ laporan: { jumlah: j, hari_ini, per_tanggal } }: { laporan: Laporan }) {
  const rincian = [
    ['Tunai', j.tunai],
    ['Transfer', j.transfer],
    ['Online', j.online],
    ['Tagihan dipotong dari jaminan', j.jaminan],
    ['Ganti rugi dari jaminan', j.ganti_rugi],
  ] as const;
  return (
    <dl className="grid gap-x-8 rounded-xl border border-garis bg-kertas px-5 py-2 sm:grid-cols-2">
      <Angka nama="Uang masuk" nilai={rupiah(j.pemasukan)}>
        {rincian
          .filter(([, n]) => n !== 0)
          .map(([nama, n]) => `${nama} ${rupiah(n)}`)
          .join(', ')}
      </Angka>
      <Angka nama="Pengeluaran" nilai={rupiah(j.pengeluaran)} />
      <Angka nama={j.laba < 0 ? 'Rugi' : 'Laba'} nilai={rupiah(Math.abs(j.laba))}>
        Uang masuk dikurangi pengeluaran
      </Angka>
      <Angka nama="Hunian" nilai={`${j.terisi} dari ${j.kamar} kamar`}>
        {persen(j.terisi, j.kamar)}% terisi {per_tanggal === hari_ini ? 'hari ini' : `pada ${tanggal(per_tanggal)}`}
      </Angka>
    </dl>
  );
}

function Angka({ nama, nilai, children }: { nama: string; nilai: string; children?: React.ReactNode }) {
  return (
    <div className="py-3">
      <dt className="text-redam">{nama}</dt>
      <dd>
        <span className="block font-bold text-xl">{nilai}</span>
        {children && <span className="block text-[13px] text-redam">{children}</span>}
      </dd>
    </div>
  );
}

function Perbandingan({ laporan }: { laporan: Laporan }) {
  return (
    <Bagian judul="Perbandingan properti">
      <Tabel
        judul="Perbandingan properti"
        kolom={['Properti', 'Terisi', 'Uang masuk', 'Pengeluaran', 'Laba', 'Tunggakan hari ini']}
        angka={[1, 2, 3, 4, 5]}
      >
        {laporan.properti.map(({ id, nama, angka: a }) => (
          <tr key={id}>
            <KepalaBaris>{nama}</KepalaBaris>
            <Sel angka>
              {a.terisi} dari {a.kamar}
            </Sel>
            <Sel angka>{rupiah(a.pemasukan)}</Sel>
            <Sel angka>{rupiah(a.pengeluaran)}</Sel>
            <Sel angka>{rupiah(a.laba)}</Sel>
            <Sel angka>{rupiah(a.tunggakan)}</Sel>
          </tr>
        ))}
      </Tabel>
    </Bagian>
  );
}

function Tren({ laporan }: { laporan: Laporan }) {
  return (
    <Bagian judul="Enam bulan terakhir">
      <Tabel judul="Enam bulan terakhir" kolom={['Bulan', 'Uang masuk', 'Pengeluaran', 'Laba']} angka={[1, 2, 3]}>
        {laporan.tren.toReversed().map((t) => (
          <tr key={t.bulan}>
            <KepalaBaris>
              <span className="whitespace-nowrap">{namaBulan(t.bulan)}</span>
            </KepalaBaris>
            <Sel angka>{rupiah(t.pemasukan)}</Sel>
            <Sel angka>{rupiah(t.pengeluaran)}</Sel>
            <Sel angka>{rupiah(t.laba)}</Sel>
          </tr>
        ))}
      </Tabel>
    </Bagian>
  );
}

function Pengeluaran({ laporan }: { laporan: Laporan }) {
  if (laporan.pengeluaran.length === 0) return null;
  return (
    <Bagian judul="Pengeluaran menurut jenis">
      <Tabel judul="Pengeluaran menurut jenis" kolom={['Jenis', 'Bagian', 'Jumlah']} angka={[1, 2]}>
        {laporan.pengeluaran.map((p) => (
          <tr key={p.kategori}>
            <KepalaBaris>{NAMA_KATEGORI[p.kategori]}</KepalaBaris>
            <Sel angka>{persen(p.jumlah, laporan.jumlah.pengeluaran)}%</Sel>
            <Sel angka>{rupiah(p.jumlah)}</Sel>
          </tr>
        ))}
      </Tabel>
    </Bagian>
  );
}

function Tunggakan({ laporan }: { laporan: Laporan }) {
  const { id: organisasi } = useKos();
  const { tunggakan } = laporan.jumlah;
  return (
    <Bagian judul="Tunggakan hari ini" ket="Selalu keadaan hari ini, termasuk denda, bulan mana pun yang dibuka.">
      {tunggakan === 0 ? (
        <p>Tidak ada tagihan yang lewat jatuh tempo.</p>
      ) : (
        <>
          <p>
            Jumlah <strong>{rupiah(tunggakan)}</strong>
          </p>
          <Tabel judul="Tunggakan menurut umur" kolom={['Lewat jatuh tempo', 'Tagihan', 'Jumlah']} angka={[1, 2]}>
            {laporan.umur.map((u) => (
              <tr key={u.dari}>
                <KepalaBaris>
                  {u.sampai ? `${u.dari} sampai ${u.sampai} hari` : `Lebih dari ${u.dari - 1} hari`}
                </KepalaBaris>
                <Sel angka>{u.tagihan}</Sel>
                <Sel angka>{rupiah(u.jumlah)}</Sel>
              </tr>
            ))}
          </Tabel>
          <Link
            href={`/kos/${organisasi}/tagihan`}
            className="inline-flex min-h-11 items-center justify-self-start font-semibold text-aksen underline"
          >
            Lihat siapa yang menunggak
          </Link>
        </>
      )}
    </Bagian>
  );
}

function BarangBoros({ laporan }: { laporan: Laporan }) {
  const { id: organisasi } = useKos();
  return (
    <Bagian judul="Barang paling boros" ket={`Biaya servis setahun sampai ${tanggal(laporan.per_tanggal)}.`}>
      {laporan.barang.length === 0 ? (
        <p>Belum ada barang yang diservis.</p>
      ) : (
        <Tabel judul="Barang paling boros" kolom={['Barang', 'Servis', 'Biaya']} angka={[1, 2]}>
          {laporan.barang.map((b, i) => (
            // Satu kamar bisa punya dua barang sejenis.
            // biome-ignore lint/suspicious/noArrayIndexKey: urutannya tetap untuk satu laporan.
            <tr key={i}>
              <KepalaBaris>
                <Link
                  href={`/kos/${organisasi}/properti/${b.properti}/kamar/${b.kamar}`}
                  className="text-aksen underline"
                >
                  {NAMA_BARANG[b.jenis]} kamar {b.nomor}
                </Link>
                {laporan.properti.length > 1 && <span className="block font-normal text-redam">{b.nama_properti}</span>}
              </KepalaBaris>
              <Sel angka>{b.kali} kali</Sel>
              <Sel angka>{rupiah(b.biaya)}</Sel>
            </tr>
          ))}
        </Tabel>
      )}
    </Bagian>
  );
}

const UNDUHAN = [
  ['ringkasan', 'Ringkasan per properti'],
  ['transaksi', 'Uang masuk dan keluar'],
  ['tunggakan', 'Tunggakan hari ini'],
  ['hunian', 'Hunian setiap kamar'],
  ['barang', 'Biaya servis barang'],
] as const;

function Unduhan({ bulan }: { bulan: string }) {
  const { id: organisasi } = useKos();
  return (
    <Bagian
      judul="Unduh CSV"
      ket="Bisa dibuka di Excel dan Google Sheets. Sebagian memuat nama penghuni, jadi simpan baik-baik."
    >
      <ul className="flex flex-wrap gap-x-6">
        {UNDUHAN.map(([jenis, teks]) => (
          <li key={jenis}>
            <a
              href={`/api/v1/organisasi/${organisasi}/laporan/${jenis}?bulan=${bulan}`}
              download
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              {teks}
            </a>
          </li>
        ))}
      </ul>
    </Bagian>
  );
}
