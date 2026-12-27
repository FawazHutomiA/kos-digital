'use client';

import { useMutation, useQuery } from '@tanstack/react-query';
import Link from 'next/link';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import {
  type AkunBayar,
  type BayarOnline,
  bereskanSelisih,
  bukaBayarOnline,
  cobaBayarOnline,
  lepasMidtrans,
  type SelisihBayar,
  sambungkanMidtrans,
} from '@/lib/api';
import { rupiah } from '@/lib/bangunan';
import { waktuWib } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useSegarkan, useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';
import { HasilBayar } from '../tagihan/hasil';

export default function BayarOnlineHalaman() {
  const { id: organisasi } = useKos();
  const [ganti, setGanti] = useState(false);
  const { data, error } = useQuery({
    queryKey: ['kos', organisasi, 'pembayaran-online'],
    queryFn: async ({ signal }) => (await bukaBayarOnline({ ...api, signal, path: { organisasi } })).data,
  });
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat pembayaran online" />;
  const { akun } = data;
  return (
    <div className="grid gap-8">
      <section aria-label="Pembayaran online" className="grid justify-items-start gap-4">
        <h2 className="font-bold text-xl">Pembayaran online</h2>
        <p className="max-w-2xl">
          Penghuni membayar sewa dengan QRIS atau virtual account, dan tagihannya lunas sendiri. Uangnya masuk ke akun
          Midtrans milik Anda, tidak pernah lewat Tom Kos. Midtrans memotong biayanya dari uang yang masuk.
        </p>
        <HasilBayar />
        {!data.tersedia ? (
          <p>Pembayaran online belum dibuka di Tom Kos.</p>
        ) : akun && !ganti ? (
          <Tersambung akun={akun} onGanti={() => setGanti(true)} />
        ) : (
          <Sambungkan data={data} onTutup={akun ? () => setGanti(false) : undefined} />
        )}
      </section>
      {data.selisih.length > 0 && <Selisih selisih={data.selisih} />}
    </div>
  );
}

function Tersambung({ akun: a, onGanti }: { akun: AkunBayar; onGanti: () => void }) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi };
  const lepas = useMutation({ mutationFn: () => lepasMidtrans({ ...api, path }), onSuccess: segarkan });
  const coba = useMutation({
    mutationFn: async () => {
      const { data } = await cobaBayarOnline({ ...api, path });
      window.location.assign(data.alamat);
    },
  });
  const galat = lepas.error ?? coba.error;
  return (
    <>
      <div className="w-full max-w-2xl rounded-xl border border-garis bg-kertas p-5">
        <p className="font-bold text-lg">
          {a.uji ? 'Akun percobaan tersambung' : 'Akun Midtrans tersambung'}, berakhiran {a.akhiran}
        </p>
        <p className="text-redam">
          Oleh {a.disambungkan_oleh}, {waktuWib(a.disambungkan_pada)}
        </p>
        <p className="mt-3">
          {a.uji
            ? 'Hanya untuk mencoba. Penghuni belum bisa membayar online, dan percobaannya tidak masuk pembukuan.'
            : 'Penghuni bisa membayar dari halaman tagihannya. Catatannya dicocokkan dengan Midtrans setiap hari.'}
        </p>
      </div>
      {a.ditolak && (
        <PesanGalat>
          Midtrans menolak server key ini, jadi penghuni tidak bisa membayar online. Salin yang terbaru dari dasbor
          Midtrans, lalu ganti di sini.
        </PesanGalat>
      )}
      {galat && <PesanGalat>{pesanGalat(galat)}</PesanGalat>}
      <div className="flex flex-wrap gap-3">
        {a.uji && !a.ditolak && (
          <Tombol ragam="utama" sibuk={coba.isPending} onClick={() => coba.mutate()}>
            Coba bayar {rupiah(10_000)}
          </Tombol>
        )}
        <Tombol ragam={a.ditolak ? 'utama' : 'biasa'} onClick={onGanti}>
          Ganti server key
        </Tombol>
        <Konfirmasi
          tombol="Lepaskan"
          judul="Lepaskan akun Midtrans?"
          sibuk={lepas.isPending}
          onSetuju={() => lepas.mutate()}
        >
          Penghuni tidak bisa membayar online lagi. Pembayaran yang sudah tercatat tetap ada.
        </Konfirmasi>
      </div>
    </>
  );
}

function Sambungkan({ data, onTutup }: { data: BayarOnline; onTutup?: () => void }) {
  const { id: organisasi } = useKos();
  const kirim = useUbah(
    organisasi,
    (f) => sambungkanMidtrans({ ...api, path: { organisasi }, body: isian(f, 'kunci') }),
    () => onTutup?.(),
  );
  if (!data.dua_langkah) {
    return (
      <p className="max-w-2xl rounded-lg bg-segera-muda px-4 py-3 font-medium text-segera">
        Karena ini menentukan ke mana uang sewa masuk, nyalakan dulu verifikasi dua langkah di{' '}
        <Link href="/akun" className="underline">
          halaman Akun
        </Link>
        .
      </p>
    );
  }
  return (
    <Formulir judul="Sambungkan akun Midtrans" teks="Sambungkan" kirim={kirim} onTutup={onTutup}>
      <ol className="mb-4 grid list-decimal gap-1 pl-5">
        <li>
          Daftar di{' '}
          <a href="https://midtrans.com" target="_blank" rel="noreferrer" className="text-aksen underline">
            midtrans.com
          </a>{' '}
          dengan nama Anda atau usaha Anda, dan tunggu akunnya aktif.
        </li>
        <li>Di dasbor Midtrans, buka Settings, lalu Access Keys.</li>
        <li>Salin server key ke sini. Server key dari mode Sandbox bisa dipakai untuk mencoba dulu.</li>
      </ol>
      <Kolom
        type="password"
        label="Server key"
        name="kunci"
        autoComplete="off"
        spellCheck={false}
        bantuan="Disimpan terenkripsi dan tidak pernah ditampilkan lagi. Jangan mengirimnya lewat chat."
        galat={galatKolom(kirim.error, 'kunci')}
        className="max-w-md"
      />
    </Formulir>
  );
}

function sebab({ jenis, jumlah, jumlah_midtrans }: SelisihBayar): string {
  const midtrans = rupiah(jumlah_midtrans ?? 0);
  if (jenis === 'jumlah_beda') {
    return `Diminta ${rupiah(jumlah)}, tetapi Midtrans menerima ${midtrans}. Uang ini belum dicatat di tagihannya.`;
  }
  if (jenis === 'tidak_ada') return `Tercatat lunas ${rupiah(jumlah)}, tetapi tidak lunas di Midtrans.`;
  return `Uang yang dikembalikan menurut Midtrans ${midtrans}, berbeda dengan catatan di sini.`;
}

function Selisih({ selisih }: { selisih: SelisihBayar[] }) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const beres = useMutation({
    mutationFn: (transaksi: string) => bereskanSelisih({ ...api, path: { organisasi, transaksi } }),
    onSuccess: segarkan,
  });
  return (
    <section aria-label="Perlu diperiksa" className="grid gap-3">
      <h2 className="font-bold text-xl">Perlu diperiksa ({selisih.length})</h2>
      <p className="max-w-2xl">
        Catatan Tom Kos dan Midtrans berbeda. Bandingkan dengan dasbor Midtrans, betulkan catatannya di tagihan
        penghuni, lalu tandai beres.
      </p>
      {beres.error && <PesanGalat>{pesanGalat(beres.error)}</PesanGalat>}
      <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
        {selisih.map((s) => (
          <li key={s.id} className="grid justify-items-start gap-2 py-4">
            <Link
              href={`/kos/${organisasi}/penghuni/${s.kontrak}`}
              className="inline-flex min-h-11 items-center break-words font-semibold text-aksen underline"
            >
              {s.nama}, kamar {s.nomor} di {s.nama_properti}
            </Link>
            <p>{sebab(s)}</p>
            <p className="break-all text-redam">
              {waktuWib(s.dibuat_pada)} · Order ID {s.id}
            </p>
            <Tombol sibuk={beres.isPending && beres.variables === s.id} onClick={() => beres.mutate(s.id)}>
              Tandai beres
            </Tombol>
          </li>
        ))}
      </ul>
    </section>
  );
}
