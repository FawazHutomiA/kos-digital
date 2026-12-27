'use client';

import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { kembalikanUang, type LewatKembali, type Pembayaran } from '@/lib/api';
import { bacaRupiah, rupiah } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom } from '@/lib/klien';
import { useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';

/** Tanggal hari ini di WIB. API yang memastikan batasnya menurut lokasi kos. */
const hariIni = () => new Date(Date.now() + 7 * 3_600_000).toISOString().slice(0, 10);

/** Uang dari satu pembayaran yang belum dikembalikan. */
export const sisaUang = (p: Pembayaran) =>
  (p.jumlah ?? 0) - p.pengembalian.reduce((n, k) => n + (k.status === 'gagal' ? 0 : k.jumlah), 0);

export function Kembalikan({ pembayaran: p, onTutup }: { pembayaran: Pembayaran; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  // Satu kunci untuk satu formulir, supaya uangnya tidak dikembalikan dua kali.
  const [kunci] = useState(() => crypto.randomUUID());
  const [lewat, setLewat] = useState<LewatKembali>(p.bisa_kembali ? 'midtrans' : 'manual');
  const ubah = useUbah(
    organisasi,
    (f) => {
      const { jumlah, alasan, tanggal } = isian(f, 'jumlah', 'alasan', 'tanggal');
      const body = { kunci, jumlah: bacaRupiah(jumlah), alasan, tanggal: tanggal || hariIni(), lewat };
      return kembalikanUang({ ...api, path: { organisasi, pembayaran: p.id }, body });
    },
    onTutup,
  );
  const galat = (kolom: string) => galatKolom(ubah.error, kolom);
  return (
    <Formulir
      judul={`Kembalikan uang dari ${rupiah(p.jumlah ?? 0)}`}
      teks={lewat === 'midtrans' ? 'Kembalikan sekarang' : 'Catat pengembalian'}
      bahaya
      kirim={ubah}
      onTutup={onTutup}
    >
      <p className="mb-3">
        {lewat === 'midtrans'
          ? 'Midtrans mengirim uangnya ke pembayar dari saldo Anda. Ini tidak bisa dibatalkan.'
          : 'Serahkan atau transfer uangnya sendiri, lalu catat di sini.'}{' '}
        Bagian tagihan yang tadinya lunas dengan uang ini terbuka lagi.
      </p>
      <div className="grid gap-x-4 sm:grid-cols-2">
        {p.bisa_kembali && (
          <Pilihan
            label="Lewat"
            value={lewat}
            onChange={(e) => setLewat(e.target.value as LewatKembali)}
            galat={galat('lewat')}
          >
            <option value="midtrans">Midtrans</option>
            <option value="manual">Saya serahkan sendiri</option>
          </Pilihan>
        )}
        <Kolom
          label="Jumlah (rupiah)"
          name="jumlah"
          inputMode="numeric"
          autoComplete="off"
          bantuan={`Paling banyak ${rupiah(sisaUang(p))}.`}
          galat={galat('jumlah')}
        />
        {lewat === 'manual' && (
          <Kolom
            type="date"
            label="Tanggal diserahkan"
            name="tanggal"
            required
            min={p.tanggal}
            defaultValue={hariIni()}
            galat={galat('tanggal')}
          />
        )}
        <Kolom
          label="Alasan"
          name="alasan"
          autoComplete="off"
          bantuan="Terlihat oleh penghuni."
          galat={galat('alasan')}
        />
      </div>
    </Formulir>
  );
}
