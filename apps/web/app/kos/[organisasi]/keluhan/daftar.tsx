import Link from 'next/link';
import { Lencana } from '@/komponen/lencana';
import type { Keluhan, OrganisasiSaya } from '@/lib/api';
import { NAMA_BARANG } from '@/lib/bangunan';
import { waktuWib } from '@/lib/format';

export const letakKeluhan = (k: Pick<Keluhan, 'nomor' | 'nama_properti'>) =>
  `${k.nomor === null ? 'Area bersama' : `Kamar ${k.nomor}`} · ${k.nama_properti}`;

/** Yang menunggu tindakan pengelola: belum beres, atau pelapornya tidak kunjung menjawab. */
export const perluDikerjakan = (k: Keluhan) =>
  k.langkah.includes('selesaikan') || (!k.laporan_saya && k.langkah.includes('tutup'));

/** Alamat formulir laporan yang sudah terisi letaknya. */
export function alamatLapor(kos: OrganisasiSaya, properti: string, kamar: string, barang?: string) {
  return `/kos/${kos.id}/keluhan/baru?properti=${properti}&kamar=${kamar}${barang ? `&barang=${barang}` : ''}`;
}

export function DaftarKeluhan({ organisasi, keluhan }: { organisasi: string; keluhan: Keluhan[] }) {
  return (
    <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
      {keluhan.map((k) => (
        <li key={k.id}>
          <Link
            href={`/kos/${organisasi}/keluhan/${k.id}`}
            className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-5 py-4 hover:bg-latar"
          >
            <span className="min-w-0">
              <span className="line-clamp-2 break-words font-semibold">
                {k.jenis && `${NAMA_BARANG[k.jenis]}: `}
                {k.isi}
              </span>
              <span className="block text-redam">{letakKeluhan(k)}</span>
              <span className="block text-redam">
                {k.pelapor}, {waktuWib(k.dibuat_pada)}
              </span>
            </span>
            <Lencana ragam={`keluhan_${k.status}`} />
          </Link>
        </li>
      ))}
    </ul>
  );
}
