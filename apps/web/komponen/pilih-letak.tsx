import type { TipeKamar } from '@/lib/api';
import { Pilihan } from './kolom';

export function PilihLantai({ jumlah, awal, galat }: { jumlah: number; awal?: number; galat?: string }) {
  return (
    <Pilihan label="Lantai" name="lantai" defaultValue={awal} galat={galat}>
      {Array.from({ length: jumlah }, (_, i) => i + 1).map((l) => (
        <option key={l} value={l}>
          Lantai {l}
        </option>
      ))}
    </Pilihan>
  );
}

export function PilihTipe({ tipe, awal, bantuan }: { tipe: TipeKamar[]; awal?: string; bantuan?: string }) {
  return (
    <Pilihan label="Tipe kamar" name="tipe" defaultValue={awal} bantuan={bantuan}>
      {tipe.map((t) => (
        <option key={t.id} value={t.id}>
          {t.nama}
        </option>
      ))}
    </Pilihan>
  );
}
