'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import Link from 'next/link';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom, KolomTeks } from '@/komponen/kolom';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Terlindung } from '@/komponen/terlindung';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import {
  aturPlatform,
  bukaKonsol,
  type Pelanggan,
  perpanjangPelanggan,
  sahkanLangganan,
  type TagihanPelanggan,
  tolakLangganan,
} from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { waktuSingkat } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, kodeGalat, pesanGalat } from '@/lib/klien';
import { KEADAAN, PAKET } from '@/lib/paket';

const KUNCI = ['admin'];

export function KonsolAdmin() {
  return (
    <Terlindung>
      {(saya) =>
        saya.admin ? <Isi /> : <Kosong judul="Halaman tidak ditemukan">Periksa lagi alamat yang Anda buka.</Kosong>
      }
    </Terlindung>
  );
}

/** Kirim satu tindakan, lalu muat ulang konsolnya. */
function useTindakan<T>(kirim: (isi: T) => Promise<unknown>, onBeres?: () => void) {
  const klien = useQueryClient();
  return useMutation({
    mutationFn: kirim,
    onSuccess: async () => {
      await klien.invalidateQueries({ queryKey: KUNCI });
      onBeres?.();
    },
  });
}

function Isi() {
  const [cari, setCari] = useState('');
  const { data, error } = useQuery({
    queryKey: KUNCI,
    queryFn: async ({ signal }) => (await bukaKonsol({ ...api, signal })).data,
  });
  if (error) {
    const aksi = kodeGalat(error) === 'perlu_dua_langkah' && (
      <Link href="/akun" className={kelasTombol('utama')}>
        Buka halaman Akun
      </Link>
    );
    return <PesanGalat aksi={aksi}>{pesanGalat(error)}</PesanGalat>;
  }
  if (!data) return <Memuat teks="Memuat konsol" />;
  const terbuka = data.tagihan.filter((t) => t.tagihan.status !== 'lunas');
  const cocok = data.pelanggan.filter((p) =>
    [p.nama, ...p.owner].some((t) => t.toLowerCase().includes(cari.trim().toLowerCase())),
  );
  return (
    <div className="grid gap-8">
      <div>
        <h1 className="font-bold text-2xl">Admin platform</h1>
        <p className="text-redam">Semua tindakan di sini tercatat. Data penghuni hanya terbuka dengan izin owner.</p>
      </div>
      <section aria-label="Pembayaran langganan" className="grid gap-3">
        <h2 className="font-bold text-xl">Pembayaran langganan</h2>
        {terbuka.length === 0 ? (
          <p>Tidak ada tagihan yang belum lunas.</p>
        ) : (
          <ul className="grid gap-3">
            {terbuka.map((t) => (
              <Pembayaran key={t.tagihan.id} isi={t} />
            ))}
          </ul>
        )}
      </section>
      <section aria-label="Pelanggan" className="grid gap-3">
        <h2 className="font-bold text-xl">Pelanggan</h2>
        <Kolom
          label="Cari nama atau kontak"
          type="search"
          value={cari}
          onChange={(e) => setCari(e.target.value)}
          bantuan={`${cocok.length} dari ${data.pelanggan.length} kos`}
          className="max-w-sm"
        />
        <ul className="grid gap-3">
          {cocok.map((p) => (
            <SatuPelanggan key={p.id} pelanggan={p} />
          ))}
        </ul>
      </section>
      <CaraBayar awal={data.cara_bayar} />
    </div>
  );
}

function Pembayaran({ isi: { nama, tagihan: t } }: { isi: TagihanPelanggan }) {
  const [menolak, setMenolak] = useState(false);
  const path = { faktur: t.id };
  const sahkan = useTindakan(() => sahkanLangganan({ ...api, path }));
  const tolak = useTindakan(
    (f: HTMLFormElement) => tolakLangganan({ ...api, path, body: isian(f, 'alasan') }),
    () => setMenolak(false),
  );
  return (
    <li aria-label={`${nama}, ${t.nomor}`} className="grid gap-4 rounded-xl border border-garis bg-kertas p-5">
      <div>
        <p className="font-bold text-lg">
          {nama}, {rupiah(t.jumlah)}
        </p>
        <p className="text-redam">
          {t.nomor} · Paket {PAKET[t.paket].nama} {t.bulan} bulan · {t.kamar} kamar · dibuat{' '}
          {waktuSingkat(t.dibuat_pada)}
        </p>
        <p className="mt-2">
          {t.status === 'diperiksa'
            ? `Sudah ditransfer atas nama ${t.pengirim}. Cocokkan dengan mutasi rekening.`
            : 'Belum ditransfer menurut owner.'}
        </p>
      </div>
      {sahkan.error && <PesanGalat>{pesanGalat(sahkan.error)}</PesanGalat>}
      {menolak ? (
        <Formulir
          judul="Transfer tidak ditemukan"
          kirim={tolak}
          teks="Kirim ke owner"
          onTutup={() => setMenolak(false)}
        >
          <Kolom
            label="Alasan"
            name="alasan"
            bantuan="Dibaca owner di halaman Langganan."
            galat={galatKolom(tolak.error, 'alasan')}
          />
        </Formulir>
      ) : (
        <div className="flex flex-wrap gap-3">
          <Konfirmasi
            tombol="Uang sudah masuk"
            ragam="utama"
            judul={`Aktifkan paket ${nama}?`}
            sibuk={sahkan.isPending}
            onSetuju={() => sahkan.mutate(undefined)}
          >
            Pastikan {rupiah(t.jumlah)} sudah ada di rekening. Paketnya langsung berjalan dan tidak bisa ditarik lagi
            dari sini.
          </Konfirmasi>
          {t.status === 'diperiksa' && <Tombol onClick={() => setMenolak(true)}>Tidak ditemukan</Tombol>}
        </div>
      )}
    </li>
  );
}

function SatuPelanggan({ pelanggan: p }: { pelanggan: Pelanggan }) {
  const [menambah, setMenambah] = useState(false);
  const kirim = useTindakan(
    (f: HTMLFormElement) => {
      const { hari, alasan } = isian(f, 'hari', 'alasan');
      return perpanjangPelanggan({ ...api, path: { pelanggan: p.id }, body: { hari: Number(hari) || 0, alasan } });
    },
    () => setMenambah(false),
  );
  const galat = (kolom: string) => galatKolom(kirim.error, kolom);
  return (
    <li aria-label={p.nama} className="grid gap-3 rounded-xl border border-garis bg-kertas p-5">
      <div>
        <p className="font-bold text-lg">{p.nama}</p>
        {p.owner.map((o) => (
          <p key={o} className="break-words text-redam">
            {o}
          </p>
        ))}
        <p className="mt-2">
          Paket {PAKET[p.paket].nama} · {KEADAAN[p.keadaan]}
          {p.sampai && ` · sampai ${tanggal(p.sampai)}`}
        </p>
        <p className="text-redam">
          {p.kamar} kamar{p.kamar_dibayar !== null && ` (dibayar ${p.kamar_dibayar})`} · {p.penjaga} penjaga ·{' '}
          {p.ai_sebulan} pertanyaan asisten bulan ini
        </p>
      </div>
      {menambah ? (
        <Formulir judul="Tambah masa berlaku" kirim={kirim} teks="Tambah" onTutup={() => setMenambah(false)}>
          <Kolom
            label="Berapa hari"
            name="hari"
            inputMode="numeric"
            defaultValue="30"
            galat={galat('hari')}
            className="max-w-40"
          />
          <Kolom label="Alasan" name="alasan" bantuan="Masuk catatan admin." galat={galat('alasan')} />
        </Formulir>
      ) : (
        <div className="flex flex-wrap gap-3">
          {p.sampai && <Tombol onClick={() => setMenambah(true)}>Tambah masa berlaku</Tombol>}
          {p.bantuan && (
            <Link
              href={`/kos/${p.id}`}
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              Buka kos ini, owner sudah mengizinkan
            </Link>
          )}
        </div>
      )}
    </li>
  );
}

function CaraBayar({ awal }: { awal: string }) {
  const kirim = useTindakan((f: HTMLFormElement) => aturPlatform({ ...api, body: isian(f, 'cara_bayar') }));
  return (
    <section aria-label="Cara membayar" className="grid gap-3">
      <h2 className="font-bold text-xl">Cara membayar</h2>
      <Formulir judul="Rekening tujuan" kirim={kirim}>
        <KolomTeks
          label="Petunjuk transfer"
          name="cara_bayar"
          defaultValue={awal}
          bantuan="Bank, nomor rekening, dan nama pemiliknya. Kosongkan untuk menutup langganan berbayar."
          galat={galatKolom(kirim.error, 'cara_bayar')}
        />
        {kirim.isSuccess && (
          <p role="status" className="mb-4 text-lunas">
            Tersimpan.
          </p>
        )}
      </Formulir>
    </section>
  );
}
