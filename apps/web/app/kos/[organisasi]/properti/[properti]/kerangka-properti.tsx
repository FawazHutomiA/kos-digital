'use client';

import Link from 'next/link';
import { useParams, usePathname } from 'next/navigation';
import { createContext, use } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import type { Bangunan } from '@/lib/api';
import { pesanGalat } from '@/lib/klien';
import { useBangunan } from '@/lib/kos';
import { useKos } from '../../kerangka';

const Properti = createContext<Bangunan | null>(null);

/** Properti yang sedang dibuka, beserta tipe dan kamarnya. */
export function usePropertiIni(): Bangunan {
  const properti = use(Properti);
  if (!properti) throw new Error('usePropertiIni dipakai di luar halaman properti');
  return properti;
}

const MENU = [
  { teks: 'Kamar', path: '' },
  { teks: 'Tipe kamar', path: '/tipe' },
  { teks: 'Pengaturan', path: '/pengaturan' },
];

export function KerangkaProperti({ children }: { children: React.ReactNode }) {
  const kos = useKos();
  const { properti } = useParams<{ properti: string }>();
  const pangkal = `/kos/${kos.id}/properti/${properti}`;
  const tujuan = usePathname().slice(pangkal.length);
  const { data, error } = useBangunan(kos.id, properti);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat properti" />;
  // Rincian kamar punya judul dan jalan kembalinya sendiri.
  if (tujuan.startsWith('/kamar/')) return <Properti value={data}>{children}</Properti>;
  return (
    <Properti value={data}>
      <h2 className="font-bold text-xl">{data.nama}</h2>
      {kos.peran === 'owner' && (
        <nav aria-label={data.nama} className="mt-3">
          <ul className="flex flex-wrap gap-2 font-semibold">
            {MENU.map((m) => (
              <li key={m.path}>
                <Link
                  href={`${pangkal}${m.path}`}
                  aria-current={m.path === tujuan ? 'page' : undefined}
                  className="inline-flex min-h-11 items-center rounded-lg px-4 text-redam hover:text-tinta aria-[current=page]:bg-aksen-muda aria-[current=page]:text-aksen"
                >
                  {m.teks}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
      )}
      <div className="mt-5">{children}</div>
    </Properti>
  );
}
