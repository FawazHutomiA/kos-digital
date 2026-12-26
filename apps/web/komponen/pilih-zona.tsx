import type { ZonaWaktu } from '@/lib/api';
import { NAMA_ZONA } from '@/lib/bangunan';
import { Pilihan } from './kolom';

export function PilihZona({ awal = 'wib' }: { awal?: ZonaWaktu }) {
  return (
    <Pilihan label="Zona waktu" name="zona" defaultValue={awal}>
      {Object.entries(NAMA_ZONA).map(([zona, nama]) => (
        <option key={zona} value={zona}>
          {nama}
        </option>
      ))}
    </Pilihan>
  );
}
