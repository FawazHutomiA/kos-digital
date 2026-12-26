'use client';

import Link from 'next/link';
import { useParams, usePathname } from 'next/navigation';
import { createContext, use } from 'react';
import { Kosong } from '@/komponen/pesan';
import { Terlindung } from '@/komponen/terlindung';
import type { OrganisasiSaya, Peran } from '@/lib/api';
import { NAMA_PERAN } from '@/lib/saya';

const Kos = createContext<OrganisasiSaya | null>(null);

/** Kos yang sedang dibuka beserta peran pengguna di dalamnya. */
export function useKos(): OrganisasiSaya {
  const kos = use(Kos);
  if (!kos) throw new Error('useKos dipakai di luar halaman kos');
  return kos;
}

const MENU: { teks: string; path: string; peran: Peran[] }[] = [
  { teks: 'Properti', path: '', peran: ['owner', 'penjaga'] },
  { teks: 'Kamar saya', path: '', peran: ['penghuni'] },
  { teks: 'Penghuni', path: '/penghuni', peran: ['owner', 'penjaga'] },
  { teks: 'Tagihan', path: '/tagihan', peran: ['owner', 'penjaga', 'penghuni'] },
  { teks: 'Keluhan', path: '/keluhan', peran: ['owner', 'penjaga', 'penghuni'] },
  { teks: 'Pengeluaran', path: '/pengeluaran', peran: ['owner'] },
  { teks: 'Anggota', path: '/anggota', peran: ['owner'] },
  { teks: 'Undangan', path: '/undangan', peran: ['owner', 'penjaga'] },
  { teks: 'Riwayat', path: '/riwayat', peran: ['owner'] },
];

/** Halaman di luar menu. Aturan pertama yang cocok yang berlaku. */
const HALAMAN: [RegExp, Peran[]][] = [
  [/^\/properti\/baru$/, ['owner']],
  [/^\/properti\/[^/]+\/(tipe|pengaturan)$/, ['owner']],
  [/^\/properti\/[^/]+(\/kamar\/[^/]+(\/masuk)?)?$/, ['owner', 'penjaga']],
  [/^\/properti\/[^/]+\/bangunan$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/keluhan\/[^/]+$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/penghuni\/[^/]+$/, ['owner', 'penjaga', 'penghuni']],
];

const bolehBuka = (tujuan: string, peran: Peran) =>
  MENU.some((m) => m.path === tujuan && m.peran.includes(peran)) ||
  HALAMAN.some(([pola, boleh]) => pola.test(tujuan) && boleh.includes(peran));

export function KerangkaKos({ children }: { children: React.ReactNode }) {
  const { organisasi } = useParams<{ organisasi: string }>();
  const path = usePathname();
  return (
    <Terlindung>
      {(saya) => {
        const kos = saya.organisasi.find((o) => o.id === organisasi);
        const tujuan = path.slice(`/kos/${organisasi}`.length);
        if (!kos || !bolehBuka(tujuan, kos.peran)) {
          return (
            <Kosong judul="Halaman tidak ditemukan">
              Kos ini tidak ada, atau Anda tidak punya akses ke halaman ini.{' '}
              <Link href="/kos" className="font-semibold text-aksen underline">
                Buka kos saya
              </Link>
            </Kosong>
          );
        }
        const menu = MENU.filter((m) => m.peran.includes(kos.peran));
        // Halaman di bawah satu menu tetap menandai menunya.
        const bagian = menu.find((m) => m.path && tujuan.startsWith(m.path))?.path ?? '';
        return (
          <Kos value={kos}>
            <p className="text-redam">{NAMA_PERAN[kos.peran]}</p>
            <h1 className="font-bold text-2xl">{kos.nama}</h1>
            <nav aria-label="Kos" className="-mx-5 mt-4 mb-6 overflow-x-auto border-garis border-b px-5">
              <ul className="flex gap-6 font-semibold">
                {menu.map((m) => (
                  <li key={m.path}>
                    <Link
                      href={`/kos/${kos.id}${m.path}`}
                      aria-current={m.path === bagian ? 'page' : undefined}
                      className="block border-transparent border-b-3 py-3 text-redam hover:text-tinta aria-[current=page]:border-aksen aria-[current=page]:text-tinta"
                    >
                      {m.teks}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
            {children}
          </Kos>
        );
      }}
    </Terlindung>
  );
}
