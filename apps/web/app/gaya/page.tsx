import type { Metadata } from 'next';
import Link from 'next/link';
import { Lencana } from '@/komponen/lencana';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { ContohFormulir } from './contoh-formulir';

export const metadata: Metadata = { title: 'Dasar desain' };

export default function DasarDesain() {
  return (
    <>
      <h1 className="font-bold text-2xl">Dasar desain</h1>
      <p className="mt-1 text-redam">Bagian-bagian yang dipakai ulang di semua layar.</p>
      <Bagian judul="Status kamar">
        <div className="flex flex-wrap gap-2">
          <Lencana ragam="lunas" />
          <Lencana ragam="segera" />
          <Lencana ragam="menunggak" />
          <Lencana ragam="kosong" />
          <Lencana ragam="rusak" />
        </div>
      </Bagian>
      <Bagian judul="Tombol">
        <div className="flex flex-wrap gap-2">
          <Tombol ragam="utama">Simpan kamar</Tombol>
          <Tombol>Batal</Tombol>
          <Tombol ragam="bahaya">Batalkan pembayaran</Tombol>
          <Tombol ragam="utama" sibuk>
            Menyimpan
          </Tombol>
          <Tombol disabled>Tidak tersedia</Tombol>
        </div>
      </Bagian>
      <Bagian judul="Formulir">
        <ContohFormulir />
      </Bagian>
      <Bagian judul="Pesan">
        <div className="grid gap-3">
          <PesanGalat>Layanan sedang terganggu. Coba lagi sebentar lagi.</PesanGalat>
          <Kosong judul="Belum ada kamar">Tambahkan kamar pertama untuk mulai mencatat penghuni.</Kosong>
        </div>
      </Bagian>
      <Bagian judul="Percobaan 3D">
        <Link href="/gaya/3d" className="font-semibold text-aksen underline">
          Buka satu kamar dengan React Three Fiber
        </Link>
      </Bagian>
    </>
  );
}

function Bagian({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <section className="mt-8">
      <h2 className="mb-3 font-bold text-lg">{judul}</h2>
      {children}
    </section>
  );
}
