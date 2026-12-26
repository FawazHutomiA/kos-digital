import { useQuery, useQueryClient } from '@tanstack/react-query';
import { bukaKamar, bukaProperti, daftarProperti } from './api';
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

/** Setelah perubahan apa pun, semua data kos ini dimuat ulang, termasuk riwayatnya. */
export function useSegarkan(organisasi: string) {
  const klien = useQueryClient();
  return () => klien.invalidateQueries({ queryKey: ['kos', organisasi] });
}
