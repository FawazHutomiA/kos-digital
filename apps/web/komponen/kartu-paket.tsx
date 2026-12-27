import type { Paket } from '@/lib/api';
import { hargaPaket, PAKET } from '@/lib/paket';
import { Ikon } from './ikon';

/** Harga dan isi satu paket, dipakai di halaman depan dan halaman langganan. */
export function KartuPaket({
  paket,
  tanda,
  children,
}: {
  paket: Paket;
  /** Misalnya "Paket Anda". */
  tanda?: string;
  children: React.ReactNode;
}) {
  const p = PAKET[paket];
  const harga = hargaPaket(paket);
  return (
    <li
      aria-label={`Paket ${p.nama}`}
      className={`flex flex-col gap-4 rounded-xl border bg-kertas p-5 ${tanda ? 'border-aksen' : 'border-garis'}`}
    >
      <div>
        <div className="flex items-center justify-between gap-3">
          <h3 className="font-bold text-lg">{p.nama}</h3>
          {tanda && <span className="font-semibold text-[13px] text-aksen">{tanda}</span>}
        </div>
        <p className="text-redam">{p.untuk}</p>
      </div>
      <p>
        <span className="block font-extrabold text-2xl">{harga.utama}</span>
        <span className="text-[13px] text-redam">{harga.ket}</span>
      </p>
      <ul className="grid gap-2">
        {p.isi.map((i) => (
          <li key={i} className="flex gap-2">
            <span className="pt-1 text-lunas">
              <Ikon nama="centang" />
            </span>
            {i}
          </li>
        ))}
      </ul>
      <div className="mt-auto">{children}</div>
    </li>
  );
}
