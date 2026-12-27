'use client';

import Link from 'next/link';
import { useParams } from 'next/navigation';
import { Memuat } from '@/komponen/halaman-kecil';
import { Lencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import type { RincianKontrak } from '@/lib/api';
import { NAMA_BARANG, rupiah, tanggal } from '@/lib/bangunan';
import { waktuWib } from '@/lib/format';
import { pesanGalat } from '@/lib/klien';
import { masaSewa, NAMA_PERIODE } from '@/lib/kontrak';
import { useKontrak } from '@/lib/kos';
import { useKos } from '../../kerangka';
import { BukuTagihan } from '../../tagihan/buku';
import { HapusData } from './hapus-data';
import { Tindakan } from './tindakan';

export default function KontrakHalaman() {
  const kos = useKos();
  const { kontrak } = useParams<{ kontrak: string }>();
  const { data, error } = useKontrak(kos.id, kontrak);
  const penghuni = kos.peran === 'penghuni';
  return (
    <>
      <Link
        href={`/kos/${kos.id}${penghuni ? '' : '/penghuni'}`}
        className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
      >
        {penghuni ? 'Kamar saya' : 'Semua penghuni'}
      </Link>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat kontrak" />}
      {data && <Rincian kontrak={data} />}
    </>
  );
}

function Baris({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <div className="py-3 sm:flex sm:justify-between sm:gap-6">
      <dt className="text-redam">{judul}</dt>
      <dd className="min-w-0 break-words font-semibold sm:text-right">{children}</dd>
    </div>
  );
}

const DAFTAR = 'divide-y divide-garis rounded-xl border border-garis bg-kertas px-5';

function Rincian({ kontrak: k }: { kontrak: RincianKontrak }) {
  const { id: organisasi, peran } = useKos();
  const orang = k.data_penghuni;
  const berlaku = k.ketentuan.find((t) => t.sekarang) ?? k.ketentuan[0];
  const kamar = `Kamar ${k.nomor}, ${k.nama_properti}`;
  const sewa = masaSewa(k.sisa_hari);
  return (
    <div className="grid gap-8">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <h2 className="break-words font-bold text-xl">{k.nama}</h2>
          {peran === 'penghuni' ? (
            <p>{kamar}</p>
          ) : (
            <Link
              href={`/kos/${organisasi}/properti/${k.properti}/kamar/${k.kamar}`}
              className="inline-flex min-h-11 items-center text-aksen underline"
            >
              {kamar}
            </Link>
          )}
        </div>
        <Lencana ragam={k.tahap} />
      </div>
      {sewa && <p className="rounded-lg bg-aksen-muda px-4 py-3 font-semibold">{sewa}.</p>}
      {k.alasan_batal && <p className="rounded-lg bg-kosong-muda px-4 py-3">Dibatalkan: {k.alasan_batal}</p>}

      {peran !== 'penghuni' && <Tindakan kontrak={k} />}

      {k.tahap !== 'usulan' && <BukuTagihan kontrak={k.id} nama={k.nama} />}

      <section aria-label="Kontrak">
        <h3 className="mb-3 font-bold text-lg">Kontrak</h3>
        <dl className={DAFTAR}>
          <Baris judul="Mulai tinggal">{tanggal(k.mulai)}</Baris>
          {k.berakhir ? (
            <Baris judul="Keluar">{tanggal(k.berakhir)}</Baris>
          ) : (
            <Baris judul="Sampai">{k.sampai ? tanggal(k.sampai) : 'Tanpa batas waktu'}</Baris>
          )}
          {k.rencana_keluar && !k.berakhir && <Baris judul="Rencana keluar">{tanggal(k.rencana_keluar)}</Baris>}
          {k.harga !== null && <Baris judul="Harga">{rupiah(k.harga)} per bulan</Baris>}
          <Baris judul="Dibayar">
            {NAMA_PERIODE[berlaku?.periode_bulan ?? 1]}, jatuh tempo tanggal {k.tanggal_tagih}
          </Baris>
          {k.jaminan !== null && <Baris judul="Uang jaminan">{rupiah(k.jaminan)}</Baris>}
          {peran !== 'penghuni' && <Baris judul="Dicatat oleh">{k.dibuat_oleh}</Baris>}
        </dl>
      </section>

      {k.keluar && <HasilKeluar keluar={k.keluar} jaminan={k.jaminan ?? 0} />}

      {k.ketentuan.length > 1 && (
        <section aria-label="Riwayat ketentuan">
          <h3 className="mb-3 font-bold text-lg">Riwayat kamar dan harga</h3>
          <ol className={DAFTAR}>
            {k.ketentuan.map((t) => (
              <li key={t.berlaku} className="py-3">
                <p className="font-semibold">
                  Mulai {tanggal(t.berlaku)}
                  {t.sekarang && !k.berakhir && ' (berlaku sekarang)'}
                </p>
                <p className="text-redam">
                  Kamar {t.nomor}
                  {t.harga !== null && ` · ${rupiah(t.harga)} per bulan`} ·{' '}
                  {NAMA_PERIODE[t.periode_bulan]?.toLowerCase()}
                </p>
              </li>
            ))}
          </ol>
        </section>
      )}

      <section aria-label="Data penghuni">
        <h3 className="mb-3 font-bold text-lg">Data penghuni</h3>
        <dl className={DAFTAR}>
          <Baris judul="Nomor HP">{orang.nomor_hp ?? 'Sudah dihapus'}</Baris>
          {orang.wali && (
            <Baris judul="Orang tua atau wali">
              {orang.wali.nama}, {orang.wali.nomor_hp}
            </Baris>
          )}
          <Baris judul="Persetujuan data">{waktuWib(orang.persetujuan_pada)}</Baris>
          {peran !== 'penghuni' && (
            <Baris judul="Akun aplikasi">{orang.punya_akun ? 'Sudah tersambung' : 'Belum ada'}</Baris>
          )}
        </dl>
        {orang.nomor_hp && <HapusData kontrak={k} />}
      </section>
    </div>
  );
}

const NAMA_KONDISI = { baik: 'baik', rusak: 'rusak', hilang: 'hilang' };

function HasilKeluar({ keluar: h, jaminan }: { keluar: NonNullable<RincianKontrak['keluar']>; jaminan: number }) {
  return (
    <section aria-label="Hasil pemeriksaan keluar">
      <h3 className="mb-3 font-bold text-lg">Pemeriksaan keluar</h3>
      <dl className={DAFTAR}>
        {h.barang.map((b) => (
          <Baris key={b.jenis} judul={`${NAMA_BARANG[b.jenis]}, ${NAMA_KONDISI[b.kondisi]}`}>
            {b.biaya > 0 ? rupiah(b.biaya) : 'Tidak dipotong'}
          </Baris>
        ))}
        {h.potongan.map((p, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: daftar ini tidak pernah berubah.
          <Baris key={i} judul={p.keterangan}>
            {rupiah(p.jumlah)}
          </Baris>
        ))}
        <Baris judul="Uang jaminan">{rupiah(jaminan)}</Baris>
        <Baris judul="Jumlah potongan">{rupiah(h.jumlah_potongan)}</Baris>
        {h.untuk_tagihan > 0 && <Baris judul="Dipakai membayar tagihan">{rupiah(h.untuk_tagihan)}</Baris>}
        <Baris judul="Dikembalikan ke penghuni">{rupiah(h.dikembalikan)}</Baris>
        {h.kurang > 0 && <Baris judul="Masih harus dibayar penghuni">{rupiah(h.kurang)}</Baris>}
      </dl>
    </section>
  );
}
