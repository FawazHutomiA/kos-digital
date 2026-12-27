import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useSyncExternalStore } from 'react';
import { cobaPush, matikanPush, nyalakanPush, pengaturanKabar } from './api';
import { api, pesanGalat } from './klien';

/** Tawaran memasang dari Chrome dan Edge. Belum ada di daftar tipe browser. */
type TawaranPasang = Event & { prompt: () => Promise<{ outcome: 'accepted' | 'dismissed' }> };

let tawaran: TawaranPasang | null = null;
const pendengar = new Set<() => void>();
const kabarkan = () => {
  for (const p of pendengar) p();
};

/** Dipanggil sekali saat aplikasi dibuka. */
export function siapkanPekerja() {
  if (!('serviceWorker' in navigator)) return;
  // Tanpa pekerja latar aplikasi tetap jalan, hanya tanpa push dan halaman luring.
  navigator.serviceWorker.register('/sw.js').catch(() => {});
  window.addEventListener('beforeinstallprompt', (e) => {
    e.preventDefault();
    tawaran = e as TawaranPasang;
    kabarkan();
  });
  window.addEventListener('appinstalled', () => {
    tawaran = null;
    kabarkan();
  });
}

/** Fungsi untuk memasang aplikasi, atau kosong bila browser belum menawarkannya. */
export function usePasang() {
  const siap = useSyncExternalStore(
    (p) => {
      pendengar.add(p);
      return () => pendengar.delete(p);
    },
    () => tawaran,
    () => null,
  );
  return siap
    ? async () => {
        tawaran = null;
        await siap.prompt();
        kabarkan();
      }
    : null;
}

export const dariLayarUtama = () =>
  matchMedia('(display-mode: standalone)').matches || ('standalone' in navigator && navigator.standalone === true);

/** iPadOS mengaku sebagai Mac, tetapi hanya iPad yang punya layar sentuh. */
export const perangkatApple = (agen: string, sentuh: number) =>
  /iPhone|iPad|iPod/.test(agen) || (/Macintosh/.test(agen) && sentuh > 1);

export type Dukungan = 'bisa' | 'pasang_dulu' | 'diblokir' | 'tidak_didukung';

/** iPhone hanya menerima push untuk aplikasi yang sudah ada di layar utama. */
function dukungan(): Dukungan {
  if (perangkatApple(navigator.userAgent, navigator.maxTouchPoints) && !dariLayarUtama()) return 'pasang_dulu';
  if (!('serviceWorker' in navigator) || !('PushManager' in window) || !('Notification' in window)) {
    return 'tidak_didukung';
  }
  return Notification.permission === 'denied' ? 'diblokir' : 'bisa';
}

const KUNCI_KABAR = ['kabar'];

async function langgananIni(): Promise<PushSubscription | null> {
  const pekerja = await navigator.serviceWorker?.getRegistration('/');
  return (await pekerja?.pushManager?.getSubscription()) ?? null;
}

/** Pengaturan pemberitahuan akun ini, dan keadaannya di perangkat ini. */
export const useKabar = () =>
  useQuery({
    queryKey: KUNCI_KABAR,
    queryFn: async ({ signal }) => {
      const { data } = await pengaturanKabar({ ...api, signal });
      const langganan = await langgananIni();
      return {
        ...data,
        dukungan: dukungan(),
        // Izin bisa dicabut dari pengaturan HP tanpa sepengetahuan server.
        menyala: data.push !== null && data.push === langganan?.endpoint && Notification.permission === 'granted',
      };
    },
  });

export function useUbahKabar(kirim: () => Promise<unknown>) {
  const klien = useQueryClient();
  return useMutation({
    mutationFn: kirim,
    onSettled: () => klien.invalidateQueries({ queryKey: KUNCI_KABAR }),
  });
}

/** Penolakan dari browser, dengan kalimat yang bisa ditampilkan. */
class GalatPerangkat extends Error {}

export const pesanKabar = (galat: unknown) => (galat instanceof GalatPerangkat ? galat.message : pesanGalat(galat));

const bait = (b64: string) => Uint8Array.from(atob(b64.replace(/-/g, '+').replace(/_/g, '/')), (h) => h.charCodeAt(0));

const teks = (isi: ArrayBuffer | null) =>
  btoa(String.fromCharCode(...new Uint8Array(isi ?? new ArrayBuffer(0))))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');

/** Harus dipanggil langsung dari ketukan, karena browser hanya mau bertanya saat itu. */
export async function nyalakan(kunciServer: string) {
  if ((await Notification.requestPermission()) !== 'granted') {
    throw new GalatPerangkat('Pemberitahuan belum diizinkan. Ketuk lagi, lalu pilih Izinkan.');
  }
  const pekerja = await navigator.serviceWorker.ready;
  // Langganan lama bisa memakai kunci lain atau milik akun sebelumnya.
  await (await pekerja.pushManager.getSubscription())?.unsubscribe();
  let langganan: PushSubscription;
  try {
    langganan = await pekerja.pushManager.subscribe({
      userVisibleOnly: true,
      applicationServerKey: bait(kunciServer),
    });
  } catch {
    throw new GalatPerangkat('Browser ini tidak bisa menerima pemberitahuan. Coba dari Chrome atau Safari.');
  }
  const body = {
    alamat: langganan.endpoint,
    p256dh: teks(langganan.getKey('p256dh')),
    auth: teks(langganan.getKey('auth')),
  };
  await nyalakanPush({ ...api, body });
}

export async function matikan() {
  await matikanPush(api);
  await (await langgananIni())?.unsubscribe();
}

export const coba = () => cobaPush(api);
