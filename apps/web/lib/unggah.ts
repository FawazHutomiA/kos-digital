import { useRef } from 'react';
import { unggahBerkas } from './api';
import { kecilkan } from './foto';
import { api } from './klien';

/**
 * Kirim berkas dari sebuah isian, lalu kembalikan ID-nya. Berkas yang sudah terkirim
 * diingat, supaya mencoba lagi setelah isian lain salah tidak mengunggahnya dua kali.
 */
export function useUnggah(kirim: (isi: Blob) => Promise<{ data: { id: string } }>) {
  const terkirim = useRef(new WeakMap<File, string>());
  return async (f: HTMLFormElement, kolom: string): Promise<string[]> => {
    const daftar: string[] = [];
    for (const berkas of new FormData(f).getAll(kolom)) {
      if (!(berkas instanceof File) || berkas.size === 0) continue;
      const id = terkirim.current.get(berkas) ?? (await kirim(await kecilkan(berkas))).data.id;
      terkirim.current.set(berkas, id);
      daftar.push(id);
    }
    return daftar;
  };
}

/** Foto keluhan dan nota, yang tersimpan per properti. */
export const useUnggahProperti = (organisasi: string, properti: string) =>
  useUnggah((body) => unggahBerkas({ ...api, path: { organisasi, properti }, body }));
