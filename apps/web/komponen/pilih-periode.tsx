import { NAMA_PERIODE } from '@/lib/kontrak';
import { Pilihan } from './kolom';

export function PilihPeriode({ awal = 1, galat }: { awal?: number; galat?: string }) {
  return (
    <Pilihan label="Dibayar" name="periode" defaultValue={awal} galat={galat}>
      {Object.entries(NAMA_PERIODE).map(([bulan, nama]) => (
        <option key={bulan} value={bulan}>
          {nama}
        </option>
      ))}
    </Pilihan>
  );
}
