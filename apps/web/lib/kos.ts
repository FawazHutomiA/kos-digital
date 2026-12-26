import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { bukaKamar, bukaKontrak, bukaProperti, daftarKontrak, daftarProperti } from './api';
import { api } from './klien';

export const kunciProperti = (organisasi: string) => ['kos', organisasi, 'properti'];

export const useProperti = (organisasi: string) =>
  useQuery({
    queryKey: kunciProperti(organisasi),
    queryFn: async ({ signal }) => (await daftarProperti({ ...api, signal, path: { organisasi } })).data,
  });

export const useBangunan = (organisasi: string, properti: string) =>
  useQuery({
    queryKey: [...kunciProperti(organisasi), properti],
    queryFn: async ({ signal }) => (await bukaProperti({ ...api, signal, path: { organisasi, properti } })).data,
  });

export const useKamar = (organisasi: string, kamar: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'kamar', kamar],
    queryFn: async ({ signal }) => (await bukaKamar({ ...api, signal, path: { organisasi, kamar } })).data,
  });

export const useDaftarKontrak = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'kontrak'],
    queryFn: async ({ signal }) => (await daftarKontrak({ ...api, signal, path: { organisasi } })).data,
  });

export const useKontrak = (organisasi: string, kontrak: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'kontrak', kontrak],
    queryFn: async ({ signal }) => (await bukaKontrak({ ...api, signal, path: { organisasi, kontrak } })).data,
  });

/** Setelah perubahan apa pun, semua data kos ini dimuat ulang, termasuk riwayatnya. */
export function useSegarkan(organisasi: string) {
  const klien = useQueryClient();
  return () => klien.invalidateQueries({ queryKey: ['kos', organisasi] });
}

/** Kirim satu formulir, muat ulang data kosnya, lalu tutup formulirnya. */
export function useUbah(organisasi: string, kirim: (f: HTMLFormElement) => Promise<unknown>, onTutup: () => void) {
  const segarkan = useSegarkan(organisasi);
  return useMutation({
    mutationFn: kirim,
    onSuccess: async () => {
      await segarkan();
      onTutup();
    },
  });
}
