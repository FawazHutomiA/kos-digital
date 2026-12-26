import { Ikon, type NamaIkon } from './ikon';

const RAGAM = {
  lunas: { teks: 'Lunas', ikon: 'centang', kelas: 'bg-lunas-muda text-lunas' },
  segera: { teks: 'Segera jatuh tempo', ikon: 'jam', kelas: 'bg-segera-muda text-segera' },
  menunggak: { teks: 'Menunggak', ikon: 'seru', kelas: 'bg-menunggak-muda text-menunggak' },
  kosong: { teks: 'Kosong', ikon: 'pintu', kelas: 'bg-kosong-muda text-kosong' },
  rusak: { teks: 'Ada keluhan', ikon: 'kunciPas', kelas: 'bg-rusak-muda text-rusak' },
} satisfies Record<string, { teks: string; ikon: NamaIkon; kelas: string }>;

export type RagamLencana = keyof typeof RAGAM;

/** Status selalu tampil dengan ikon dan teks, tidak pernah hanya warna. */
export function Lencana({ ragam, children }: { ragam: RagamLencana; children?: React.ReactNode }) {
  const r = RAGAM[ragam];
  return (
    <span className={`inline-flex items-center gap-1.5 rounded-md px-2 py-1 font-semibold text-[13px] ${r.kelas}`}>
      <Ikon nama={r.ikon} />
      {children ?? r.teks}
    </span>
  );
}
