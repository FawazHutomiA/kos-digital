'use client';

import { useSyncExternalStore } from 'react';
import { nyalakan, pesanKabar, useKabar, usePasang, useUbahKabar } from '@/lib/push';
import { CaraPasangIphone } from './cara-pasang';
import { PesanGalat } from './pesan';
import { Tombol } from './tombol';

const TUTUP = 'ajakan-kabar-ditutup';
const DITUTUP = 'ajakan-kabar';

/** Mode pribadi di sebagian browser menolak penyimpanan. */
function ditutup() {
  try {
    return localStorage.getItem(TUTUP) !== null;
  } catch {
    return false;
  }
}

function tutup() {
  try {
    localStorage.setItem(TUTUP, '1');
  } catch {}
  window.dispatchEvent(new Event(DITUTUP));
}

function dengar(ubah: () => void) {
  window.addEventListener(DITUTUP, ubah);
  return () => window.removeEventListener(DITUTUP, ubah);
}

/** Ajakan memasang aplikasi dan menyalakan pemberitahuan. Sesudah ditutup, tempatnya di halaman akun. */
export function AjakanKabar() {
  const sembunyi = useSyncExternalStore(dengar, ditutup, () => true);
  const { data } = useKabar();
  const pasang = usePasang();
  const mulai = useUbahKabar(() => nyalakan(data?.kunci_push ?? ''));
  const perlu = data && !data.menyala && (data.dukungan === 'bisa' || data.dukungan === 'pasang_dulu');
  if (sembunyi || !(perlu || pasang)) return null;
  return (
    <section aria-label="Pemberitahuan di HP" className="grid gap-3 rounded-xl border border-garis bg-kertas px-5 py-4">
      <div>
        <h2 className="font-bold text-lg">Jangan sampai terlewat</h2>
        <p className="text-redam">Terima pengingat tagihan, kabar laporan, dan pengumuman langsung di perangkat ini.</p>
      </div>
      {data?.dukungan === 'pasang_dulu' && <CaraPasangIphone />}
      {mulai.error && <PesanGalat>{pesanKabar(mulai.error)}</PesanGalat>}
      <div className="flex flex-wrap gap-3">
        {perlu && data.dukungan === 'bisa' && (
          <Tombol ragam="utama" sibuk={mulai.isPending} onClick={() => mulai.mutate()}>
            Nyalakan pemberitahuan
          </Tombol>
        )}
        {pasang && <Tombol onClick={pasang}>Pasang di layar utama</Tombol>}
        <Tombol onClick={tutup}>Nanti saja</Tombol>
      </div>
    </section>
  );
}
