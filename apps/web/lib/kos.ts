import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import {
  bukaKamar,
  bukaKeluhan,
  bukaKontrak,
  bukaLaporan,
  bukaProperti,
  bukaTagihan,
  daftarKeluhan,
  daftarKontrak,
  daftarPembayaran,
  daftarPengeluaran,
  daftarPengumuman,
  daftarProperti,
  daftarSaranGanti,
  daftarTagihan,
  type Fitur,
  hitungPemakaian,
  keadaanAi,
  kotakMasuk,
  type OrganisasiSaya,
} from './api';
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

export const useDaftarTagihan = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'tagihan'],
    queryFn: async ({ signal }) => (await daftarTagihan({ ...api, signal, path: { organisasi } })).data,
  });

export const useTagihan = (organisasi: string, kontrak: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'tagihan', kontrak],
    queryFn: async ({ signal }) => (await bukaTagihan({ ...api, signal, path: { organisasi, kontrak } })).data,
  });

export const useDaftarPembayaran = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'pembayaran'],
    queryFn: async ({ signal }) => (await daftarPembayaran({ ...api, signal, path: { organisasi } })).data,
  });

export const useDaftarKeluhan = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'keluhan'],
    queryFn: async ({ signal }) => (await daftarKeluhan({ ...api, signal, path: { organisasi } })).data,
  });

export const useKeluhan = (organisasi: string, keluhan: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'keluhan', keluhan],
    queryFn: async ({ signal }) => (await bukaKeluhan({ ...api, signal, path: { organisasi, keluhan } })).data,
  });

export const useSaranGanti = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'saran-ganti'],
    queryFn: async ({ signal }) => (await daftarSaranGanti({ ...api, signal, path: { organisasi } })).data,
  });

/** Tanpa bulan, API memilih bulan ini. */
export const usePengeluaran = (organisasi: string, bulan?: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'pengeluaran', bulan ?? 'ini'],
    queryFn: async ({ signal }) =>
      (await daftarPengeluaran({ ...api, signal, path: { organisasi }, query: { bulan } })).data,
  });

export const useLaporan = (organisasi: string, bulan?: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'laporan', bulan ?? 'ini'],
    queryFn: async ({ signal }) => (await bukaLaporan({ ...api, signal, path: { organisasi }, query: { bulan } })).data,
  });

/** Hitungan untuk pilot, tanpa nama. Kegagalannya tidak mengganggu pengguna. */
export function hitungFitur(organisasi: string, fitur: Fitur, detik: number | null = null) {
  hitungPemakaian({ ...api, path: { organisasi }, body: { fitur, detik } }).catch(() => {});
}

/** Hitung sekali setiap kali halamannya dibuka. */
export function useHitungBuka({ id, bantuan }: OrganisasiSaya, fitur: Fitur) {
  useEffect(() => {
    if (!bantuan) hitungFitur(id, fitur);
  }, [id, bantuan, fitur]);
}

/** Diperiksa lagi setiap menit, dan setiap kali aplikasi dibuka kembali. */
export const useKotakMasuk = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'notifikasi'],
    queryFn: async ({ signal }) => (await kotakMasuk({ ...api, signal, path: { organisasi } })).data,
    refetchInterval: 60_000,
  });

export function useSegarkanKotak(organisasi: string) {
  const klien = useQueryClient();
  return () => klien.invalidateQueries({ queryKey: ['kos', organisasi, 'notifikasi'] });
}

export const kunciAi = (organisasi: string) => ['kos', organisasi, 'ai'];

export const useKeadaanAi = (organisasi: string) =>
  useQuery({
    queryKey: kunciAi(organisasi),
    queryFn: async ({ signal }) => (await keadaanAi({ ...api, signal, path: { organisasi } })).data,
  });

export const useDaftarPengumuman = (organisasi: string) =>
  useQuery({
    queryKey: ['kos', organisasi, 'pengumuman'],
    queryFn: async ({ signal }) => (await daftarPengumuman({ ...api, signal, path: { organisasi } })).data,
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
