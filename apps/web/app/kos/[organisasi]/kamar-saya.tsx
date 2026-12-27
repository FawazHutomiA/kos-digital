'use client';

import Link from 'next/link';
import { AjakanKabar } from '@/komponen/ajakan-kabar';
import { DaftarKontrak } from '@/komponen/daftar-kontrak';
import { Memuat } from '@/komponen/halaman-kecil';
import { Ikon } from '@/komponen/ikon';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import { alamatPilihan } from '@/lib/denah';
import { waktuSingkat } from '@/lib/format';
import { pesanGalat } from '@/lib/klien';
import { menempati } from '@/lib/kontrak';
import { useDaftarKeluhan, useDaftarKontrak, useDaftarPengumuman, useDaftarTagihan } from '@/lib/kos';
import { alamatLapor, DaftarKeluhan } from './keluhan/daftar';
import { useKos } from './kerangka';
import { keterangan } from './tagihan/keterangan';

/** Beranda penghuni: yang perlu dibayar, kamarnya, lalu kabar dan laporannya. */
export function KamarSaya() {
  const kos = useKos();
  const { id: organisasi } = kos;
  const { data, error } = useDaftarKontrak(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat kamar Anda" />;
  if (data.length === 0) {
    return (
      <Kosong judul="Belum ada kamar">
        Akun Anda belum tersambung ke kamar. Minta undangan dari pemilik atau penjaga kos.
      </Kosong>
    );
  }
  return (
    <div className="grid gap-6">
      <PengumumanTerakhir />
      <TagihanSaya />
      <AjakanKabar />
      <section aria-label="Kamar" className="grid gap-4">
        <DaftarKontrak organisasi={organisasi} kontrak={data} namaProperti={() => undefined} />
        {data
          .filter((k) => menempati(k.tahap))
          .map((k) => (
            <div key={k.id} className="flex flex-wrap gap-3 max-sm:grid">
              <Link
                href={`/kos/${organisasi}/properti/${k.properti}/bangunan${alamatPilihan({ kamar: k.kamar })}`}
                className={kelasTombol()}
              >
                Lihat kamar {k.nomor} di bangunan 3D
              </Link>
              <Link href={alamatLapor(kos, k.properti, k.kamar)} className={kelasTombol()}>
                Laporkan masalah
              </Link>
            </div>
          ))}
      </section>
      <LaporanSaya />
    </div>
  );
}

function TagihanSaya() {
  const { id: organisasi } = useKos();
  const { data, error } = useDaftarTagihan(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  // Yang sudah keluar hanya tampil bila masih ada urusannya.
  const tagihan = data?.filter((t) => !t.sudah_keluar || t.tunggakan) ?? [];
  if (tagihan.length === 0) return null;
  return (
    <section aria-label="Tagihan" className="grid gap-3">
      {tagihan.map((t) => (
        <div key={t.kontrak} className="grid gap-3 rounded-xl border border-garis bg-kertas px-5 py-4">
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
            <h2 className="font-bold text-lg">Tagihan kamar {t.nomor}</h2>
            <Lencana ragam={t.status} />
          </div>
          <p>{keterangan(t)}</p>
          <div>
            <Link href={`/kos/${organisasi}/tagihan`} className={kelasTombol(t.status === 'lunas' ? 'biasa' : 'utama')}>
              {t.status === 'lunas' ? 'Lihat tagihan' : 'Bayar dan kirim bukti'}
            </Link>
          </div>
        </div>
      ))}
    </section>
  );
}

const SEMINGGU = 7 * 24 * 3_600_000;

function PengumumanTerakhir() {
  const { id: organisasi } = useKos();
  // Pengumuman lama tetap ada di halamannya sendiri.
  const { data, dataUpdatedAt } = useDaftarPengumuman(organisasi);
  const p = data?.[0];
  if (!p || dataUpdatedAt - Date.parse(p.dibuat_pada) > SEMINGGU) return null;
  return (
    <Link
      href={`/kos/${organisasi}/pengumuman`}
      className="flex gap-3 rounded-xl bg-aksen-muda px-5 py-4 hover:bg-terisi-muda"
    >
      <span className="pt-1 text-aksen">
        <Ikon nama="pengumuman" />
      </span>
      <span className="min-w-0">
        <span className="block break-words font-bold">{p.judul}</span>
        <span className="line-clamp-2 break-words">{p.isi}</span>
        <span className="block text-redam">{waktuSingkat(p.dibuat_pada)}</span>
      </span>
    </Link>
  );
}

function LaporanSaya() {
  const { id: organisasi } = useKos();
  const { data } = useDaftarKeluhan(organisasi);
  const aktif = data?.keluhan.filter((k) => k.laporan_saya && k.status !== 'selesai') ?? [];
  if (aktif.length === 0) return null;
  return (
    <section aria-label="Laporan yang berjalan">
      <h2 className="mb-3 font-bold text-lg">Laporan yang berjalan</h2>
      <DaftarKeluhan organisasi={organisasi} keluhan={aktif} />
    </section>
  );
}
