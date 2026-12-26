import type { IsiGalat, KodeGalat } from './api';
import { createClient, createConfig } from './api/client';

/** Dipakai komponen server, langsung ke API tanpa lewat domain publik. */
export const klienServer = () =>
  createClient(createConfig({ baseUrl: (process.env.API_URL ?? 'http://127.0.0.1:8080').replace(/\/+$/, '') }));

/** Dipakai browser, selalu lewat domain yang sama dengan halaman. */
export const klienBrowser = createClient(createConfig({ baseUrl: '' }));

/** Dipakai di setiap panggilan dari browser. Kegagalan dilempar sebagai `IsiGalat`. */
export const api = { client: klienBrowser, throwOnError: true } as const;

export const TIDAK_TERHUBUNG = 'Server tidak bisa dihubungi. Periksa koneksi, lalu coba lagi.';

/** Ambil kalimat yang aman ditampilkan dari kegagalan apa pun. */
export function pesanGalat(galat: unknown): string {
  return isiGalat(galat)?.pesan ?? TIDAK_TERHUBUNG;
}

export const kodeGalat = (galat: unknown): KodeGalat | undefined => isiGalat(galat)?.kode;

/** Pesan untuk satu isian, atau kosong bila kegagalannya tentang hal lain. */
export function galatKolom(galat: unknown, kolom: string): string | undefined {
  const isi = isiGalat(galat);
  return isi?.kolom === kolom ? isi.pesan : undefined;
}

/** Pesan yang tidak menunjuk isian tertentu. */
export const galatUmum = (galat: unknown): string | undefined =>
  galat && !isiGalat(galat)?.kolom ? pesanGalat(galat) : undefined;

function isiGalat(galat: unknown): IsiGalat | undefined {
  const cocok = typeof galat === 'object' && galat !== null && 'kode' in galat && 'pesan' in galat;
  return cocok ? (galat as IsiGalat) : undefined;
}

/** Hanya halaman di aplikasi ini. Tautan dari luar tidak boleh mengalihkan pengguna ke situs lain. */
export function tujuanAman(ke: string | null): string {
  return ke && /^\/(?![/\\])[\w/-]*(\?[\w=&-]*)?$/.test(ke) ? ke : '/kos';
}
