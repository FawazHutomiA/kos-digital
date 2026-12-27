'use client';

import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { Lencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { type BukuKontrak, batalkanTagihan, hapusDenda, type Tagihan } from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { api, pesanGalat } from '@/lib/klien';
import { tambahHari } from '@/lib/kontrak';
import { useSegarkan, useTagihan } from '@/lib/kos';
import { useKos } from '../kerangka';
import { Alasan } from './alasan';
import { Bayar, TEKS_BAYAR } from './bayar';
import { BayarOnline, Menunggu } from './bayar-online';
import { DaftarPembayaran } from './pembayaran';

/** Tagihan dan pembayaran satu kontrak, dengan tindakan sesuai peran yang membukanya. */
export function BukuTagihan({ kontrak, nama }: { kontrak: string; nama: string }) {
  const { id: organisasi } = useKos();
  const { data, error } = useTagihan(organisasi, kontrak);
  return (
    <section aria-label={`Tagihan ${nama}`} className="grid gap-4">
      <h3 className="font-bold text-lg">Tagihan</h3>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat tagihan" />}
      {data && <Buku kontrak={kontrak} buku={data} />}
    </section>
  );
}

function Buku({ kontrak, buku: b }: { kontrak: string; buku: BukuKontrak }) {
  const { peran } = useKos();
  const [bayar, setBayar] = useState<'online' | 'catat'>();
  const tutup = () => setBayar(undefined);
  const online = b.online_minimal !== null;
  const bisaBayar = b.bisa_bayar && (peran !== 'penghuni' || b.bisa_unggah);
  return (
    <>
      <Ringkasan buku={b} />
      {peran === 'penghuni' && b.bisa_bayar && (b.sisa ?? 0) > 0 && (
        <div className="rounded-lg bg-aksen-muda px-4 py-3">
          <p className="font-semibold">{online ? 'Cara bayar lain' : 'Cara bayar'}</p>
          <p className="whitespace-pre-line break-words">
            {b.cara_bayar || 'Tanyakan cara pembayarannya kepada pemilik kos.'}
          </p>
        </div>
      )}
      {b.online_menunggu.map((t) => (
        <Menunggu key={t.id} transaksi={t} />
      ))}
      {bayar === 'online' && online && <BayarOnline kontrak={kontrak} buku={b} onTutup={tutup} />}
      {bayar === 'catat' && bisaBayar && <Bayar kontrak={kontrak} buku={b} onTutup={tutup} />}
      {!bayar && (
        <div className="flex flex-wrap gap-3 empty:hidden">
          {online && (
            <Tombol ragam="utama" onClick={() => setBayar('online')}>
              Bayar online
            </Tombol>
          )}
          {bisaBayar && (
            <Tombol ragam={online ? 'biasa' : 'utama'} onClick={() => setBayar('catat')}>
              {TEKS_BAYAR[peran]}
            </Tombol>
          )}
        </div>
      )}
      {b.tagihan.length === 0 ? (
        <p className="text-redam">Belum ada tagihan.</p>
      ) : (
        <ul aria-label="Daftar tagihan" className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
          {b.tagihan.map((t) => (
            <SatuTagihan key={t.id} tagihan={t} />
          ))}
        </ul>
      )}
      {b.pembayaran.length > 0 && (
        <div className="grid gap-3">
          <h4 className="font-bold">Pembayaran</h4>
          <DaftarPembayaran pembayaran={b.pembayaran} />
        </div>
      )}
    </>
  );
}

function Ringkasan({ buku: b }: { buku: BukuKontrak }) {
  const berikut = b.tagihan.findLast((t) => t.status === 'segera' || t.status === 'mendatang');
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <Lencana ragam={b.status} />
      {(b.tunggakan ?? 0) > 0 && <strong>Tunggakan {rupiah(b.tunggakan ?? 0)}</strong>}
      {berikut && (
        <span>
          Jatuh tempo berikutnya {tanggal(berikut.dari)}
          {berikut.sisa !== null && `, ${rupiah(berikut.sisa)}`}
        </span>
      )}
      {(b.saldo ?? 0) > 0 && (
        <span>
          Kelebihan bayar {rupiah(b.saldo ?? 0)}
          {!berikut && ', perlu dikembalikan'}
        </span>
      )}
    </div>
  );
}

function SatuTagihan({ tagihan: t }: { tagihan: Tagihan }) {
  const { id: organisasi, peran } = useKos();
  const [batal, setBatal] = useState(false);
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi, tagihan: t.id };
  const denda = useMutation({ mutationFn: () => hapusDenda({ ...api, path }), onSuccess: segarkan });
  const rincian = [
    t.denda ? `Denda ${rupiah(t.denda)}` : null,
    t.denda_dihapus ? 'Denda dihapus' : null,
    t.terbayar ? `Terbayar ${rupiah(t.terbayar)}` : null,
  ].filter(Boolean);
  const belumLunas = (t.sisa ?? 0) > 0;
  return (
    <li className="grid gap-3 py-4">
      <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div className="min-w-0">
          <p className="font-semibold">
            {t.sampai
              ? `${tanggal(t.dari)} sampai ${tanggal(tambahHari(t.sampai, -1))}`
              : 'Kekurangan saat proses keluar'}
          </p>
          <p>
            {t.jumlah !== null && `${rupiah(t.jumlah)} · `}Jatuh tempo {tanggal(t.dari)}
          </p>
          {rincian.length > 0 && <p className="text-redam">{rincian.join(' · ')}</p>}
          {belumLunas && t.sisa !== t.jumlah && <p className="font-semibold">Sisa {rupiah(t.sisa ?? 0)}</p>}
          {t.alasan_batal && <p className="break-words text-redam">Dibatalkan: {t.alasan_batal}</p>}
        </div>
        <Lencana ragam={t.status} />
      </div>
      {denda.error && <PesanGalat>{pesanGalat(denda.error)}</PesanGalat>}
      {peran === 'owner' &&
        belumLunas &&
        (batal ? (
          <Alasan
            judul="Batalkan tagihan ini"
            teks="Batalkan tagihan"
            kirim={(alasan) => batalkanTagihan({ ...api, path, body: { alasan } })}
            onTutup={() => setBatal(false)}
          />
        ) : (
          <div className="flex flex-wrap gap-3">
            {(t.denda ?? 0) > 0 && (
              <Tombol sibuk={denda.isPending} onClick={() => denda.mutate()}>
                Hapus denda
              </Tombol>
            )}
            <Tombol onClick={() => setBatal(true)}>Batalkan tagihan</Tombol>
          </div>
        ))}
    </li>
  );
}
