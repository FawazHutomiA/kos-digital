import Link from 'next/link';
import type { RingkasKontrak } from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { masaSewa } from '@/lib/kontrak';
import { Lencana } from './lencana';

export function DaftarKontrak({
  organisasi,
  kontrak,
  namaProperti,
}: {
  organisasi: string;
  kontrak: RingkasKontrak[];
  namaProperti: (id: string) => string | undefined;
}) {
  return (
    <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
      {kontrak.map((k) => (
        <li key={k.id}>
          <Link
            href={`/kos/${organisasi}/penghuni/${k.id}`}
            className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-5 py-4 hover:bg-latar"
          >
            <span className="min-w-0">
              <span className="block break-words font-semibold">{k.nama}</span>
              <span className="block text-redam">
                {['Kamar', k.nomor].join(' ')}
                {namaProperti(k.properti) && ` · ${namaProperti(k.properti)}`}
                {k.harga !== null && ` · ${rupiah(k.harga)}`}
              </span>
              <span className="block text-redam">{keterangan(k)}</span>
            </span>
            <Lencana ragam={k.tahap} />
          </Link>
        </li>
      ))}
    </ul>
  );
}

function keterangan(k: RingkasKontrak): string {
  if (k.berakhir) return `${tanggal(k.mulai)} sampai ${tanggal(k.berakhir)}`;
  if (k.rencana_keluar) return `Rencana keluar ${tanggal(k.rencana_keluar)}`;
  return masaSewa(k.sisa_hari) ?? `Mulai ${tanggal(k.mulai)}`;
}
