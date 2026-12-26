import { Ikon, type NamaIkon } from './ikon';

const RAGAM = {
  lunas: { teks: 'Lunas', ikon: 'centang', kelas: 'bg-lunas-muda text-lunas' },
  segera: { teks: 'Segera jatuh tempo', ikon: 'jam', kelas: 'bg-segera-muda text-segera' },
  menunggak: { teks: 'Menunggak', ikon: 'seru', kelas: 'bg-menunggak-muda text-menunggak' },
  mendatang: { teks: 'Belum jatuh tempo', ikon: 'kalender', kelas: 'bg-kosong-muda text-kosong' },
  menunggu: { teks: 'Menunggu pengesahan', ikon: 'jam', kelas: 'bg-aksen text-white' },
  sah: { teks: 'Sah', ikon: 'centang', kelas: 'bg-lunas-muda text-lunas' },
  ditolak: { teks: 'Ditolak', ikon: 'silang', kelas: 'bg-menunggak-muda text-menunggak' },
  kosong: { teks: 'Kosong', ikon: 'pintu', kelas: 'bg-kosong-muda text-kosong' },
  dipesan: { teks: 'Dipesan', ikon: 'kalender', kelas: 'bg-dipesan-muda text-dipesan' },
  terisi: { teks: 'Terisi', ikon: 'orang', kelas: 'bg-terisi-muda text-terisi' },
  akan_kosong: { teks: 'Akan kosong', ikon: 'keluar', kelas: 'bg-akan-kosong-muda text-akan-kosong' },
  usulan: { teks: 'Menunggu persetujuan', ikon: 'jam', kelas: 'bg-aksen text-white' },
  akan_masuk: { teks: 'Akan masuk', ikon: 'kalender', kelas: 'bg-dipesan-muda text-dipesan' },
  aktif: { teks: 'Tinggal', ikon: 'orang', kelas: 'bg-terisi-muda text-terisi' },
  akan_keluar: { teks: 'Akan keluar', ikon: 'keluar', kelas: 'bg-akan-kosong-muda text-akan-kosong' },
  selesai: { teks: 'Sudah keluar', ikon: 'centang', kelas: 'bg-kosong-muda text-kosong' },
  batal: { teks: 'Dibatalkan', ikon: 'silang', kelas: 'bg-kosong-muda text-kosong' },
  keluhan_baru: { teks: 'Baru', ikon: 'kunciPas', kelas: 'bg-rusak-muda text-rusak' },
  keluhan_dikerjakan: { teks: 'Dikerjakan', ikon: 'jam', kelas: 'bg-terisi-muda text-terisi' },
  keluhan_menunggu_konfirmasi: { teks: 'Menunggu konfirmasi', ikon: 'orang', kelas: 'bg-aksen text-white' },
  keluhan_selesai: { teks: 'Selesai', ikon: 'centang', kelas: 'bg-kosong-muda text-kosong' },
  ganti: { teks: 'Sebaiknya diganti', ikon: 'seru', kelas: 'bg-segera-muda text-segera' },
  beres: { teks: 'Tidak ada keluhan', ikon: 'centang', kelas: 'bg-kosong-muda text-kosong' },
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
