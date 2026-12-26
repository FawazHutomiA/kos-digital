import { galatUmum } from '@/lib/klien';
import { PesanGalat } from './pesan';
import { Tombol } from './tombol';

/**
 * Bingkai formulir dengan pesan galat dan tombolnya. Tanpa `noValidate`, karena
 * hanya browser yang tahu tanggal yang baru terisi sebagian.
 */
export function Formulir({
  judul,
  kirim,
  teks = 'Simpan',
  bahaya = false,
  onTutup,
  children,
}: {
  judul: string;
  kirim: { mutate: (f: HTMLFormElement) => void; isPending: boolean; error: unknown };
  teks?: string;
  bahaya?: boolean;
  onTutup?: () => void;
  children: React.ReactNode;
}) {
  const umum = galatUmum(kirim.error);
  return (
    <form
      aria-label={judul}
      className="max-w-2xl rounded-xl border border-garis bg-kertas p-5"
      onSubmit={(e) => {
        e.preventDefault();
        kirim.mutate(e.currentTarget);
      }}
    >
      <h3 className="mb-3 font-bold text-lg">{judul}</h3>
      {children}
      {umum && (
        <div className="mb-4">
          <PesanGalat>{umum}</PesanGalat>
        </div>
      )}
      <div className="flex flex-wrap gap-3">
        <Tombol type="submit" ragam={bahaya ? 'bahaya' : 'utama'} sibuk={kirim.isPending}>
          {teks}
        </Tombol>
        {onTutup && <Tombol onClick={onTutup}>Batal</Tombol>}
      </div>
    </form>
  );
}
