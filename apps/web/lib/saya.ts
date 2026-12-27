import { type QueryClient, useQuery } from '@tanstack/react-query';
import { type Peran, saya } from './api';
import { api, kodeGalat } from './klien';

export const KUNCI_SAYA = ['saya'];

/** Akun yang sedang masuk. `null` berarti belum masuk. */
export const useSaya = () =>
  useQuery({
    queryKey: KUNCI_SAYA,
    queryFn: async ({ signal }) => {
      try {
        return (await saya({ ...api, signal })).data;
      } catch (galat) {
        if (kodeGalat(galat) === 'belum_masuk') return null;
        throw galat;
      }
    },
    staleTime: 30_000,
  });

/** Data akun sebelumnya di perangkat yang sama tidak boleh tertinggal. */
const lupakanData = (klien: QueryClient) =>
  klien.removeQueries({ predicate: ({ queryKey: [jenis] }) => ['kos', 'sesi', 'kabar'].includes(String(jenis)) });

/** Dipanggil setelah API membuka sesi baru. */
export function sudahMasuk(klien: QueryClient) {
  lupakanData(klien);
  klien.resetQueries({ queryKey: KUNCI_SAYA });
}

/** Dipanggil setelah API mengakhiri sesi ini. */
export function sudahKeluar(klien: QueryClient) {
  klien.setQueryData(KUNCI_SAYA, null);
  lupakanData(klien);
}

export const NAMA_PERAN: Record<Peran, string> = { owner: 'Owner', penjaga: 'Penjaga', penghuni: 'Penghuni' };
