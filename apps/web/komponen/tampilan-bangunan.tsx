'use client';

import dynamic from 'next/dynamic';
import { Component, useCallback, useState, useSyncExternalStore } from 'react';
import type { Denah, Pilihan } from '@/lib/denah';
import type { Letak } from '@/lib/tata';
import { Denah2d } from './denah-2d';
import { Memuat } from './halaman-kecil';
import { Tombol } from './tombol';

// three.js hanya diunduh saat bangunan 3D benar-benar ditampilkan.
const Kanvas = dynamic(() => import('./kos3d/kanvas'), {
  ssr: false,
  loading: () => <Memuat teks="Menyiapkan tampilan 3D" />,
});

type Props = { denah: Denah; pilihan: Pilihan; letak: Letak[]; onPilih: (p: Pilihan) => void };

/** Bangunan 3D, atau denah 2D bila 3D tidak didukung, gagal, atau tidak diinginkan. */
export function TampilanBangunan(props: Props) {
  const didukung = useSyncExternalStore(tanpaLangganan, adaWebgl, () => null);
  const [keadaan, setKeadaan] = useState<'3d' | '2d' | 'gagal'>('3d');
  const [ulang, setUlang] = useState(0);
  const gagal = useCallback(() => setKeadaan('gagal'), []);
  const tigaD = didukung !== false && keadaan === '3d';
  return (
    <div className="max-lg:contents">
      <div className="z-10 h-[45svh] min-h-72 overflow-hidden rounded-xl border border-garis bg-[#dfe5ea] max-lg:[@media(min-height:40rem)]:sticky max-lg:[@media(min-height:40rem)]:top-0 lg:h-[min(62svh,36rem)]">
        {didukung === null && <Memuat teks="Memeriksa dukungan 3D" />}
        {didukung && tigaD && (
          <Penangkap onGagal={gagal}>
            <Kanvas {...props} ulang={ulang} onGagal={gagal} />
          </Penangkap>
        )}
        {!tigaD && <Denah2d {...props} />}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-3 max-lg:mb-6">
        {tigaD && <Tombol onClick={() => setUlang((n) => n + 1)}>Kembalikan kamera</Tombol>}
        {didukung && (
          <Tombol onClick={() => setKeadaan(tigaD ? '2d' : '3d')}>
            {tigaD ? 'Tampilkan denah 2D' : 'Tampilkan 3D'}
          </Tombol>
        )}
        {didukung === false && (
          <p className="text-redam">Perangkat ini tidak mendukung 3D, jadi yang tampil denah 2D. Fungsinya sama.</p>
        )}
        {didukung && keadaan === 'gagal' && (
          <p role="status" className="text-redam">
            Tampilan 3D berhenti di perangkat ini, jadi diganti denah 2D.
          </p>
        )}
      </div>
    </div>
  );
}

const tanpaLangganan = () => () => {};

let hasil: boolean | undefined;

/** Dicoba sekali saja. Konteksnya langsung dilepas, karena jumlahnya dibatasi browser. */
function adaWebgl(): boolean {
  if (hasil === undefined) {
    try {
      const gl = document.createElement('canvas').getContext('webgl2');
      hasil = gl !== null;
      gl?.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      hasil = false;
    }
  }
  return hasil;
}

/** Kegagalan di 3D, termasuk berkas yang gagal diunduh, tidak boleh mematikan halamannya. */
class Penangkap extends Component<{ children: React.ReactNode; onGagal: () => void }, { gagal: boolean }> {
  state = { gagal: false };
  static getDerivedStateFromError = () => ({ gagal: true });
  componentDidCatch() {
    this.props.onGagal();
  }
  render() {
    return this.state.gagal ? null : this.props.children;
  }
}
