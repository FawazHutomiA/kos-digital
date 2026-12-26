import type { Properti } from '@/lib/api';

/** Satu pilihan untuk penghuni, beberapa untuk penjaga. */
export function PilihProperti({
  judul,
  properti,
  banyak,
  awal = [],
  galat,
}: {
  judul: string;
  properti: Properti[];
  banyak: boolean;
  awal?: string[];
  galat?: string;
}) {
  return (
    <fieldset>
      <legend className="font-semibold">{judul}</legend>
      {properti.length === 0 && <p className="mt-1 text-redam">Belum ada properti.</p>}
      {properti.map((p) => (
        <label key={p.id} className="flex min-h-11 items-center gap-3">
          <input
            type={banyak ? 'checkbox' : 'radio'}
            name="properti"
            value={p.id}
            defaultChecked={awal.includes(p.id)}
            className="size-5"
          />
          {p.nama}
        </label>
      ))}
      {galat && <p className="text-[13px] text-menunggak">{galat}</p>}
    </fieldset>
  );
}

export const propertiTerpilih = (f: HTMLFormElement) => new FormData(f).getAll('properti').map(String);
