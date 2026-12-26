import { useQuery } from '@tanstack/react-query';
import { daftarProperti } from './api';
import { api } from './klien';

export const kunciProperti = (organisasi: string) => ['kos', organisasi, 'properti'];

export const useProperti = (organisasi: string) =>
  useQuery({
    queryKey: kunciProperti(organisasi),
    queryFn: async ({ signal }) => (await daftarProperti({ ...api, signal, path: { organisasi } })).data,
  });
