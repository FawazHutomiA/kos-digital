import { type QueryClient, useQuery } from '@tanstack/react-query';
import { useSyncExternalStore } from 'react';
import { type Peran, saya } from './api';
import { api, kodeGalat } from './klien';

export const KUNCI_SAYA = ['saya'];

const tanpaLangganan = () => () => {};

/**
 * Akun yang sedang masuk. `null` berarti belum masuk.
 *
 * Bagian halaman dihidupkan browser satu per satu. Bila kepala halaman sudah selesai membaca akun
 * sebelum isinya hidup, isi itu tetap harus mulai dari keadaan memuat, sama seperti kiriman server.
 */
export function useSaya() {
  const hidup = useSyncExternalStore(
    tanpaLangganan,
    () => true,
    () => false,
  );
  const { data, error, isPending, isFetching, refetch } = useQuery({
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
  return {
    data: hidup ? data : undefined,
    error: hidup ? error : null,
    isPending: !hidup || isPending,
    isFetching,
    refetch,
  };
}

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
