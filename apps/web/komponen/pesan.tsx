import { Ikon } from './ikon';

/** Kegagalan yang perlu diketahui pengguna, dengan jalan keluar bila ada. */
export function PesanGalat({ children, aksi }: { children: React.ReactNode; aksi?: React.ReactNode }) {
  return (
    <div
      role="alert"
      className="flex flex-wrap items-center gap-3 rounded-lg bg-menunggak-muda px-4 py-3 text-menunggak"
    >
      <Ikon nama="seru" />
      <p className="min-w-0 flex-1 basis-60 font-medium">{children}</p>
      {aksi}
    </div>
  );
}

export function Kosong({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <div className="rounded-lg border border-garis border-dashed bg-kertas px-6 py-8 text-center">
      <p className="font-bold">{judul}</p>
      <p className="mt-1 text-redam">{children}</p>
    </div>
  );
}
