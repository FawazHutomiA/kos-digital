import type { RingkasTagihan } from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';

export function keterangan(t: RingkasTagihan): string {
  if (t.tunggakan) return `Tunggakan ${rupiah(t.tunggakan)}`;
  if (t.sudah_keluar && t.saldo) return `Kelebihan ${rupiah(t.saldo)} perlu dikembalikan`;
  if (!t.jatuh_tempo) return 'Tidak ada tagihan';
  return `Jatuh tempo ${tanggal(t.jatuh_tempo)}${t.sisa === null ? '' : `, ${rupiah(t.sisa)}`}`;
}
