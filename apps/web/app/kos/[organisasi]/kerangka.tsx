'use client';

import Link from 'next/link';
import { useParams, usePathname } from 'next/navigation';
import { createContext, use, useEffect } from 'react';
import { Ikon, type NamaIkon } from '@/komponen/ikon';
import { Kosong } from '@/komponen/pesan';
import { Terlindung } from '@/komponen/terlindung';
import { type OrganisasiSaya, type Peran, tandaiDibaca } from '@/lib/api';
import { tanggal } from '@/lib/bangunan';
import { api } from '@/lib/klien';
import { useKotakMasuk, useSegarkanKotak } from '@/lib/kos';
import { NAMA_PERAN } from '@/lib/saya';

const Kos = createContext<OrganisasiSaya | null>(null);

/** Kos yang sedang dibuka beserta peran pengguna di dalamnya. */
export function useKos(): OrganisasiSaya {
  const kos = use(Kos);
  if (!kos) throw new Error('useKos dipakai di luar halaman kos');
  return kos;
}

/** Ikon hanya dipakai di navigasi bawah milik penghuni. */
const MENU: { teks: string; path: string; peran: Peran[]; ikon?: NamaIkon }[] = [
  { teks: 'Properti', path: '', peran: ['owner', 'penjaga'] },
  { teks: 'Kamar saya', path: '', peran: ['penghuni'], ikon: 'pintu' },
  { teks: 'Penghuni', path: '/penghuni', peran: ['owner', 'penjaga'] },
  { teks: 'Tagihan', path: '/tagihan', peran: ['owner', 'penjaga', 'penghuni'], ikon: 'tagihan' },
  { teks: 'Keluhan', path: '/keluhan', peran: ['owner', 'penjaga', 'penghuni'], ikon: 'kunciPas' },
  { teks: 'Pengumuman', path: '/pengumuman', peran: ['owner', 'penjaga', 'penghuni'], ikon: 'pengumuman' },
  { teks: 'Pengeluaran', path: '/pengeluaran', peran: ['owner'] },
  { teks: 'Laporan', path: '/laporan', peran: ['owner'] },
  { teks: 'Anggota', path: '/anggota', peran: ['owner'] },
  { teks: 'Undangan', path: '/undangan', peran: ['owner', 'penjaga'] },
  { teks: 'Riwayat', path: '/riwayat', peran: ['owner'] },
  { teks: 'Langganan', path: '/langganan', peran: ['owner'] },
];

/** Halaman di luar menu. Aturan pertama yang cocok yang berlaku. */
const HALAMAN: [RegExp, Peran[]][] = [
  [/^\/asisten$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/pembayaran-online$/, ['owner']],
  [/^\/kotak-masuk$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/properti\/baru$/, ['owner']],
  [/^\/properti\/[^/]+\/(tipe|pengaturan|impor)$/, ['owner']],
  [/^\/properti\/[^/]+(\/kamar\/[^/]+(\/masuk)?)?$/, ['owner', 'penjaga']],
  [/^\/properti\/[^/]+\/bangunan$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/keluhan\/[^/]+$/, ['owner', 'penjaga', 'penghuni']],
  [/^\/penghuni\/[^/]+$/, ['owner', 'penjaga', 'penghuni']],
];

const bolehBuka = (tujuan: string, peran: Peran) =>
  MENU.some((m) => m.path === tujuan && m.peran.includes(peran)) ||
  HALAMAN.some(([pola, boleh]) => pola.test(tujuan) && boleh.includes(peran));

const MENU_ATAS = {
  bingkai: '-mx-5 mt-4 mb-6 overflow-x-auto border-garis border-b px-5',
  daftar: 'flex gap-5 font-semibold',
  // Tidak boleh menyusut, supaya menunya bergeser dan tulisannya tidak bertumpuk.
  butir: 'flex-none',
  tautan:
    'block border-transparent border-b-3 py-3 text-redam hover:text-tinta aria-[current=page]:border-aksen aria-[current=page]:text-tinta',
};

/** Penghuni memakai HP dengan satu tangan, jadi menunya di bawah layar kecil. */
const MENU_BAWAH = {
  bingkai:
    'max-sm:fixed max-sm:inset-x-0 max-sm:bottom-0 max-sm:z-20 max-sm:border-t max-sm:bg-kertas max-sm:pb-[env(safe-area-inset-bottom)] border-garis max-sm:mt-0 mt-4 mb-6 max-sm:mb-0 sm:border-b',
  butir: 'min-w-0',
  daftar: 'flex font-semibold max-sm:grid max-sm:grid-cols-4 sm:gap-6',
  tautan:
    'text-redam hover:text-tinta max-sm:flex max-sm:min-h-14 max-sm:flex-col max-sm:items-center max-sm:justify-center max-sm:gap-1 max-sm:text-[12px] sm:block sm:border-transparent sm:border-b-3 sm:py-3 sm:aria-[current=page]:border-aksen aria-[current=page]:text-aksen',
};

const TOMBOL_KEPALA =
  'inline-flex min-h-11 min-w-11 flex-none items-center justify-center gap-2 rounded-lg border border-garis bg-kertas px-3 font-semibold hover:border-redam aria-[current=page]:border-aksen';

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
        // Halaman di bawah satu menu tetap menandai menunya. Asisten dan kotak masuk punya tombolnya sendiri.
        const bagian = ['/asisten', '/kotak-masuk'].includes(tujuan)
          ? null
          : tujuan === '/pembayaran-online'
            ? '/tagihan'
            : (menu.find((m) => m.path && tujuan.startsWith(m.path))?.path ?? '');
        const kelas = kos.peran === 'penghuni' ? MENU_BAWAH : MENU_ATAS;
        return (
          <Kos value={kos}>
            <div className="flex items-start justify-between gap-4">
              <div className="min-w-0">
                <p className="text-redam">{NAMA_PERAN[kos.peran]}</p>
                <h1 className="break-words font-bold text-2xl">{kos.nama}</h1>
              </div>
              {/* Asisten dan kotak masuk milik owner, bukan milik tim yang sedang membantu. */}
              {!kos.bantuan && (
                <div className="flex flex-none gap-2">
                  <Link
                    href={`/kos/${kos.id}/asisten`}
                    aria-current={tujuan === '/asisten' ? 'page' : undefined}
                    className={TOMBOL_KEPALA}
                  >
                    <Ikon nama="tanya" />
                    <span className="max-sm:sr-only">Asisten</span>
                  </Link>
                  <TautanKotakMasuk organisasi={kos.id} tujuan={tujuan} />
                </div>
              )}
            </div>
            <Batasan kos={kos} />
            {kos.hapus_pada && <Ditutup kos={kos} pada={kos.hapus_pada} />}
            <nav aria-label="Kos" className={kelas.bingkai}>
              <ul className={kelas.daftar}>
                {menu.map((m) => (
                  <li key={m.path} className={kelas.butir}>
                    <Link
                      href={`/kos/${kos.id}${m.path}`}
                      aria-current={m.path === bagian ? 'page' : undefined}
                      className={kelas.tautan}
                    >
                      {kos.peran === 'penghuni' && m.ikon && (
                        <span className="sm:hidden">
                          <Ikon nama={m.ikon} />
                        </span>
                      )}
                      {m.teks}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
            {/* Isi terakhir tidak boleh tertutup navigasi bawah. */}
            <div className={kos.peran === 'penghuni' ? 'mt-6 pb-20 sm:mt-0 sm:pb-0' : undefined}>{children}</div>
          </Kos>
        );
      }}
    </Terlindung>
  );
}

/** Kenapa kos ini sedang tidak bisa diubah. Yang menolaknya tetap API. */
function Batasan({ kos }: { kos: OrganisasiSaya }) {
  if (!kos.bantuan && !kos.terkunci) return null;
  return (
    <p className="mt-4 rounded-lg bg-segera-muda px-4 py-3 font-medium text-segera">
      {kos.bantuan ? (
        'Anda membuka kos ini sebagai tim Tom Kos. Semua yang Anda buka tercatat dan dilihat owner. Tidak ada yang bisa diubah.'
      ) : kos.peran === 'owner' ? (
        <>
          Langganan kos ini berakhir. Data hanya bisa dibaca dan diunduh sampai Anda{' '}
          <Link href={`/kos/${kos.id}/langganan`} className="underline">
            memilih paket
          </Link>
          .
        </>
      ) : (
        'Kos ini sedang hanya bisa dibaca. Hubungi owner kos Anda bila perlu mengubah sesuatu.'
      )}
    </p>
  );
}

/** Semua anggota diberi tahu, supaya penghuni sempat menyimpan catatannya. */
function Ditutup({ kos, pada }: { kos: OrganisasiSaya; pada: string }) {
  return (
    <p className="mt-4 rounded-lg bg-segera-muda px-4 py-3 font-medium text-segera">
      Kos ini ditutup, dan semua datanya dihapus pada {tanggal(pada)}.{' '}
      {kos.peran === 'owner' && !kos.bantuan ? (
        <Link href={`/kos/${kos.id}/langganan`} className="underline">
          Batalkan penutupan
        </Link>
      ) : (
        'Simpan catatan yang masih Anda perlukan.'
      )}
    </p>
  );
}

/** Jumlah kabar baru, sekaligus menandai kabar tentang halaman yang sedang dibuka. */
function TautanKotakMasuk({ organisasi, tujuan }: { organisasi: string; tujuan: string }) {
  const { data } = useKotakMasuk(organisasi);
  const segarkan = useSegarkanKotak(organisasi);
  const adaKabar = data?.notifikasi.some((n) => !n.dibaca && n.tujuan === tujuan) ?? false;
  useEffect(() => {
    if (!adaKabar) return;
    // Kegagalannya tidak mengganggu. Kabarnya hanya tetap dianggap baru.
    tandaiDibaca({ ...api, path: { organisasi }, body: { tujuan } }).then(segarkan, () => {});
  }, [adaKabar, organisasi, tujuan, segarkan]);
  const baru = data?.belum_dibaca ?? 0;
  return (
    <Link
      href={`/kos/${organisasi}/kotak-masuk`}
      aria-label={baru > 0 ? `Kotak masuk, ${baru} kabar baru` : 'Kotak masuk'}
      aria-current={tujuan === '/kotak-masuk' ? 'page' : undefined}
      className={TOMBOL_KEPALA}
    >
      <Ikon nama="lonceng" />
      <span className="max-sm:hidden">Kotak masuk</span>
      {baru > 0 && (
        <span className="min-w-6 rounded-full bg-aksen px-1.5 text-center text-[13px] text-white">
          {baru > 99 ? '99+' : baru}
        </span>
      )}
    </Link>
  );
}
