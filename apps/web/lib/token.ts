'use client';

import { useSyncExternalStore } from 'react';

const diam = () => () => {};

/**
 * Token dari bagian alamat setelah tanda #. Bagian itu tidak pernah dikirim ke
 * server, jadi token tidak tercatat di log mana pun.
 *
 * Token dipindahkan ke penyimpanan tab, supaya tetap ada setelah pengguna masuk
 * dan tidak tertinggal di riwayat browser. `undefined` berarti belum terbaca.
 */
export function useToken(nama: string): string | null | undefined {
  return useSyncExternalStore<string | null | undefined>(
    diam,
    () => {
      const dariAlamat = window.location.hash.slice(1);
      if (dariAlamat) {
        sessionStorage.setItem(nama, dariAlamat);
        window.history.replaceState(window.history.state, '', window.location.pathname);
      }
      return sessionStorage.getItem(nama);
    },
    () => undefined,
  );
}

export const lupakanToken = (nama: string) => sessionStorage.removeItem(nama);
