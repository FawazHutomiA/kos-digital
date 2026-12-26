/** Kerangka halaman dengan satu formulir, misalnya masuk dan daftar. */
export function HalamanKecil({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <div className="mx-auto max-w-md rounded-xl border border-garis bg-kertas p-6 sm:p-8">
      <h1 className="mb-5 font-bold text-2xl">{judul}</h1>
      {children}
    </div>
  );
}

export function Memuat({ teks = 'Memuat' }: { teks?: string }) {
  return (
    <div role="status" className="h-40 animate-pulse rounded-xl border border-garis bg-kertas">
      <span className="sr-only">{teks}</span>
    </div>
  );
}
