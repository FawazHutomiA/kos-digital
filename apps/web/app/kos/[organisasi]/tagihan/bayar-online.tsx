'use client';

import { useMutation } from '@tanstack/react-query';
import { Formulir } from '@/komponen/formulir';
import { Kolom } from '@/komponen/kolom';
import { PesanGalat } from '@/komponen/pesan';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { type BayarMenunggu, type BukuKontrak, bayarOnline, periksaTransaksi } from '@/lib/api';
import { bacaRupiah, isianHarga, rupiah } from '@/lib/bangunan';
import { waktuWib } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useSegarkan, useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';
import { usulanJumlah } from './bayar';

/** Membuat halaman bayar di Midtrans, lalu langsung membukanya. */
export function BayarOnline({ kontrak, buku, onTutup }: { kontrak: string; buku: BukuKontrak; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const minimal = buku.online_minimal ?? 0;
  const ubah = useUbah(
    organisasi,
    async (f) => {
      const body = { jumlah: bacaRupiah(isian(f, 'jumlah').jumlah) };
      const { data } = await bayarOnline({ ...api, path: { organisasi, kontrak }, body });
      window.location.assign(data.alamat);
    },
    onTutup,
  );
  return (
    <Formulir judul="Bayar online" teks="Lanjut ke Midtrans" kirim={ubah} onTutup={onTutup}>
      <p className="mb-3">
        Anda membayar dengan QRIS atau virtual account di halaman Midtrans. Uangnya langsung masuk ke akun pemilik kos,
        dan tagihannya lunas sendiri.
      </p>
      <Kolom
        label="Jumlah (rupiah)"
        name="jumlah"
        inputMode="numeric"
        autoComplete="off"
        defaultValue={isianHarga(Math.max(usulanJumlah(buku), minimal))}
        bantuan={`Paling sedikit ${rupiah(minimal)}, paling banyak ${rupiah(buku.sisa ?? 0)}.`}
        galat={galatKolom(ubah.error, 'jumlah')}
        className="max-w-sm"
      />
    </Formulir>
  );
}

/** Halaman bayar yang sudah dibuat, misalnya virtual account yang belum ditransfer. */
export function Menunggu({ transaksi: t }: { transaksi: BayarMenunggu }) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const periksa = useMutation({
    mutationFn: async () => (await periksaTransaksi({ ...api, path: { organisasi, transaksi: t.id } })).data,
    onSuccess: segarkan,
  });
  return (
    <div className="grid gap-3 rounded-xl border border-garis bg-kertas p-5">
      <div>
        <p className="font-semibold">Pembayaran online {rupiah(t.jumlah)} belum diterima</p>
        <p className="text-redam">Bisa dibayar sampai {waktuWib(t.kedaluwarsa)}.</p>
      </div>
      {periksa.error && <PesanGalat>{pesanGalat(periksa.error)}</PesanGalat>}
      <div className="flex flex-wrap items-center gap-3">
        <a href={t.alamat} className={kelasTombol()}>
          Lanjutkan pembayaran
        </a>
        <Tombol sibuk={periksa.isPending} onClick={() => periksa.mutate()}>
          Saya sudah bayar
        </Tombol>
        <p role="status">{periksa.data?.status === 'menunggu' && 'Midtrans belum menerima uangnya.'}</p>
      </div>
    </div>
  );
}
