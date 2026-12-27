'use client';

import { type UseMutationResult, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { KodeQr } from '@/komponen/bagikan';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom } from '@/komponen/kolom';
import { KolomKode } from '@/komponen/kolom-kode';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import {
  aktifkanDuaLangkah,
  aturAkun,
  bukaDuaLangkah,
  gantiKataSandi,
  matikanDuaLangkah,
  type RahasiaDuaLangkah,
  type Saya,
  siapkanDuaLangkah,
} from '@/lib/api';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { KUNCI_SAYA } from '@/lib/saya';

const KUNCI_DUA_LANGKAH = ['sesi', 'dua-langkah'];

export const useDuaLangkah = () =>
  useQuery({
    queryKey: KUNCI_DUA_LANGKAH,
    queryFn: async ({ signal }) => (await bukaDuaLangkah({ ...api, signal })).data,
  });

/** Kata sandi sekarang, untuk membuktikan bahwa yang mengubah memang pemiliknya. */
export function SandiSekarang({ galat, name = 'kata_sandi' }: { galat: unknown; name?: string }) {
  return (
    <KolomSandi
      label="Kata sandi sekarang"
      name={name}
      autoComplete="current-password"
      galat={galatKolom(galat, name)}
      className="max-w-sm"
    />
  );
}

export function Butir({
  judul,
  keterangan,
  children,
}: {
  judul: string;
  keterangan: React.ReactNode;
  children?: React.ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 py-4">
      <div className="min-w-0 flex-1 basis-60">
        <p className="font-semibold">{judul}</p>
        <p className="break-words text-redam">{keterangan}</p>
      </div>
      {children}
    </div>
  );
}

type Terbuka = 'data' | 'sandi' | 'dua-langkah';

export function Keamanan({ saya }: { saya: Saya }) {
  const [terbuka, setTerbuka] = useState<Terbuka>();
  const [kabar, setKabar] = useState('');
  const { data, error } = useDuaLangkah();
  const buka = (bagian: Terbuka) => {
    setKabar('');
    setTerbuka(bagian);
  };
  const selesai = (teks: string) => {
    setTerbuka(undefined);
    setKabar(teks);
  };
  const tutup = () => setTerbuka(undefined);
  if (terbuka === 'data') return <DataAkun saya={saya} onSelesai={selesai} onTutup={tutup} />;
  if (terbuka === 'sandi') return <KataSandi onSelesai={selesai} onTutup={tutup} />;
  if (terbuka === 'dua-langkah' && data) {
    return data.aktif ? (
      <Matikan onSelesai={selesai} onTutup={tutup} />
    ) : (
      <Nyalakan onSelesai={selesai} onTutup={tutup} />
    );
  }
  return (
    <div className="grid gap-3">
      <div className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
        <Butir judul="Data akun" keterangan={[saya.nama, saya.email, saya.nomor_hp].filter(Boolean).join(' · ')}>
          <Tombol onClick={() => buka('data')}>Ubah data akun</Tombol>
        </Butir>
        <Butir judul="Kata sandi" keterangan="Perangkat lain dikeluarkan setelah kata sandi diganti.">
          <Tombol onClick={() => buka('sandi')}>Ganti kata sandi</Tombol>
        </Butir>
        {data ? (
          <Butir
            judul="Verifikasi dua langkah"
            keterangan={
              data.aktif
                ? `Menyala. Tersisa ${data.kode_cadangan} kode cadangan.${data.wajib ? ' Wajib untuk admin platform.' : ''}`
                : data.wajib
                  ? 'Belum menyala. Akun admin platform wajib memakainya.'
                  : 'Belum menyala. Dengan ini, kata sandi yang bocor saja tidak cukup untuk masuk.'
            }
          >
            {!data.aktif && (
              <Tombol ragam="utama" onClick={() => buka('dua-langkah')}>
                Nyalakan verifikasi
              </Tombol>
            )}
            {data.aktif && !data.wajib && <Tombol onClick={() => buka('dua-langkah')}>Matikan verifikasi</Tombol>}
          </Butir>
        ) : (
          <div className="py-4">
            {error ? <PesanGalat>{pesanGalat(error)}</PesanGalat> : <Memuat teks="Memuat verifikasi" />}
          </div>
        )}
      </div>
      <p role="status" className="font-semibold text-lunas empty:hidden">
        {kabar}
      </p>
    </div>
  );
}

type Props = { onSelesai: (kabar: string) => void; onTutup: () => void };

/** Kirim formulir, muat ulang akun dan sesinya, lalu lanjutkan. */
function useUbahAkun<T>(kirim: (f: HTMLFormElement) => Promise<T>, onBeres: (hasil: T) => void) {
  const klien = useQueryClient();
  return useMutation({
    mutationFn: kirim,
    onSuccess: async (hasil) => {
      onBeres(hasil);
      await Promise.all([
        klien.invalidateQueries({ queryKey: KUNCI_SAYA }),
        klien.invalidateQueries({ queryKey: ['sesi'] }),
      ]);
    },
  });
}

function DataAkun({ saya, onSelesai, onTutup }: Props & { saya: Saya }) {
  const ubah = useUbahAkun(
    (f) => {
      const { email, nomor_hp, ...sisa } = isian(f, 'nama', 'email', 'nomor_hp', 'kata_sandi');
      return aturAkun({ ...api, body: { ...sisa, email: email || null, nomor_hp: nomor_hp || null } });
    },
    () => onSelesai('Data akun tersimpan.'),
  );
  return (
    <Formulir judul="Ubah data akun" kirim={ubah} onTutup={onTutup}>
      <Kolom
        label="Nama Anda"
        name="nama"
        autoComplete="name"
        defaultValue={saya.nama}
        galat={galatKolom(ubah.error, 'nama')}
        className="max-w-sm"
      />
      <Kolom
        label="Email"
        name="email"
        inputMode="email"
        autoComplete="email"
        autoCapitalize="none"
        defaultValue={saya.email ?? ''}
        bantuan="Email atau nomor HP dipakai untuk masuk. Salah satunya boleh kosong."
        galat={galatKolom(ubah.error, 'email')}
        className="max-w-sm"
      />
      <Kolom
        label="Nomor HP"
        name="nomor_hp"
        type="tel"
        autoComplete="tel"
        defaultValue={saya.nomor_hp ?? ''}
        galat={galatKolom(ubah.error, 'nomor_hp')}
        className="max-w-sm"
      />
      <SandiSekarang galat={ubah.error} />
    </Formulir>
  );
}

function KataSandi({ onSelesai, onTutup }: Props) {
  const ubah = useUbahAkun(
    (f) => gantiKataSandi({ ...api, body: isian(f, 'kata_sandi_lama', 'kata_sandi') }),
    () => onSelesai('Kata sandi sudah diganti. Perangkat lain harus masuk lagi.'),
  );
  return (
    <Formulir judul="Ganti kata sandi" kirim={ubah} onTutup={onTutup}>
      <SandiSekarang galat={ubah.error} name="kata_sandi_lama" />
      <KolomSandi
        label="Kata sandi baru"
        name="kata_sandi"
        autoComplete="new-password"
        galat={galatKolom(ubah.error, 'kata_sandi')}
        className="max-w-sm"
      />
    </Formulir>
  );
}

function Matikan({ onSelesai, onTutup }: Props) {
  const ubah = useUbahAkun(
    (f) => matikanDuaLangkah({ ...api, body: isian(f, 'kata_sandi', 'kode') }),
    () => onSelesai('Verifikasi dua langkah sudah mati.'),
  );
  return (
    <Formulir judul="Matikan verifikasi dua langkah" kirim={ubah} teks="Matikan" bahaya onTutup={onTutup}>
      <SandiSekarang galat={ubah.error} />
      <KolomKode galat={galatKolom(ubah.error, 'kode')} />
    </Formulir>
  );
}

/** Tiga langkah: buktikan kata sandi, pindai kode QR, lalu simpan kode cadangan. */
function Nyalakan({ onSelesai, onTutup }: Props) {
  const klien = useQueryClient();
  const [cadangan, setCadangan] = useState<string[]>();
  const siapkan = useMutation({
    mutationFn: async (f: HTMLFormElement) => (await siapkanDuaLangkah({ ...api, body: isian(f, 'kata_sandi') })).data,
  });
  const aktifkan = useMutation({
    mutationFn: async (f: HTMLFormElement) => (await aktifkanDuaLangkah({ ...api, body: isian(f, 'kode') })).data,
    onSuccess: ({ kode }) => setCadangan(kode),
  });
  if (cadangan) {
    return (
      <KodeCadangan
        kode={cadangan}
        onSelesai={() => {
          onSelesai('Verifikasi dua langkah sudah menyala.');
          klien.invalidateQueries({ queryKey: ['sesi'] });
          klien.invalidateQueries({ queryKey: KUNCI_SAYA });
        }}
      />
    );
  }
  if (siapkan.data) return <Pindai rahasia={siapkan.data} aktifkan={aktifkan} onTutup={onTutup} />;
  return (
    <Formulir judul="Nyalakan verifikasi dua langkah" kirim={siapkan} teks="Lanjut" onTutup={onTutup}>
      <p className="mb-4">
        Setiap masuk, Anda akan diminta kode dari aplikasi autentikator, misalnya Google Authenticator. Pasang
        aplikasinya di HP Anda dulu.
      </p>
      <SandiSekarang galat={siapkan.error} />
    </Formulir>
  );
}

function Pindai({
  rahasia: r,
  aktifkan,
  onTutup,
}: {
  rahasia: RahasiaDuaLangkah;
  aktifkan: UseMutationResult<unknown, unknown, HTMLFormElement>;
  onTutup: () => void;
}) {
  return (
    <Formulir judul="Hubungkan aplikasi autentikator" kirim={aktifkan} teks="Nyalakan" onTutup={onTutup}>
      <div className="mb-4 flex flex-wrap items-start gap-5">
        <KodeQr isi={r.alamat} label="Kode QR untuk aplikasi autentikator" />
        <div className="min-w-0 flex-1 basis-60">
          <p>Pindai kode ini dengan aplikasi autentikator. Bila Tom Kos terbuka di HP yang sama:</p>
          <a href={r.alamat} className="inline-flex min-h-11 items-center font-semibold text-aksen underline">
            Buka aplikasi autentikator
          </a>
          <p className="text-redam">Atau ketik kunci ini di aplikasinya:</p>
          <p className="break-words font-mono font-semibold" data-testid="kunci-autentikator">
            {r.rahasia.match(/.{1,4}/g)?.join(' ')}
          </p>
        </div>
      </div>
      <Kolom
        label="Kode verifikasi"
        name="kode"
        bantuan="Enam angka yang muncul di aplikasi. Perangkat lain akan dikeluarkan."
        inputMode="numeric"
        autoComplete="one-time-code"
        galat={galatKolom(aktifkan.error, 'kode')}
        className="max-w-sm"
      />
    </Formulir>
  );
}

function KodeCadangan({ kode, onSelesai }: { kode: string[]; onSelesai: () => void }) {
  const [tersalin, setTersalin] = useState<boolean>();
  const salin = () =>
    navigator.clipboard.writeText(kode.join('\n')).then(
      () => setTersalin(true),
      () => setTersalin(false),
    );
  return (
    <section aria-label="Kode cadangan" className="max-w-2xl rounded-xl border-2 border-aksen bg-kertas p-5">
      <h3 className="font-bold text-lg">Simpan kode cadangan ini</h3>
      <p className="mt-2">
        Kode ini dipakai untuk masuk bila HP Anda hilang. Setiap kode berlaku sekali, dan tidak akan ditampilkan lagi.
        Simpan di luar HP ini, misalnya ditulis di kertas.
      </p>
      <ol className="mt-4 grid gap-x-8 gap-y-1 rounded-lg bg-latar px-5 py-4 font-mono sm:grid-cols-2">
        {kode.map((k) => (
          <li key={k}>{k}</li>
        ))}
      </ol>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <Tombol onClick={salin}>Salin semua</Tombol>
        <Tombol ragam="utama" onClick={onSelesai}>
          Sudah saya simpan
        </Tombol>
        <span role="status" className="text-redam">
          {tersalin === true && 'Kode tersalin.'}
          {tersalin === false && 'Tidak bisa menyalin. Tulis kodenya di kertas.'}
        </span>
      </div>
    </section>
  );
}
