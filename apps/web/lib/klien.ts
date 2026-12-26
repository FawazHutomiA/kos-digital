import type { IsiGalat } from './api';
import { createClient, createConfig } from './api/client';

/** Dipakai komponen server, langsung ke API tanpa lewat domain publik. */
export const klienServer = () =>
  createClient(createConfig({ baseUrl: (process.env.API_URL ?? 'http://127.0.0.1:8080').replace(/\/+$/, '') }));

/** Dipakai browser, selalu lewat domain yang sama dengan halaman. */
export const klienBrowser = createClient(createConfig({ baseUrl: '' }));

export const TIDAK_TERHUBUNG = 'Server tidak bisa dihubungi. Periksa koneksi, lalu coba lagi.';

/** Ambil kalimat yang aman ditampilkan dari kegagalan apa pun. */
export function pesanGalat(galat: unknown): string {
  if (typeof galat === 'object' && galat !== null && 'kode' in galat && 'pesan' in galat) {
    return (galat as IsiGalat).pesan;
  }
  return TIDAK_TERHUBUNG;
}
