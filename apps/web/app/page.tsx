import Link from 'next/link';
import { kelasTombol } from '@/komponen/tombol';

export default function Beranda() {
  return (
    <div className="max-w-xl py-6 sm:py-12">
      <h1 className="font-extrabold text-3xl leading-tight sm:text-4xl">Lihat, klik, dan tanya kos Anda.</h1>
      <p className="mt-4 text-lg text-redam">
        Tom Kos membantu pemilik, penjaga, dan penghuni mengurus kos dari satu tempat.
      </p>
      <div className="mt-7 flex flex-wrap gap-3">
        <Link href="/daftar" className={kelasTombol('utama')}>
          Daftar sebagai owner
        </Link>
        <Link href="/masuk" className={kelasTombol()}>
          Masuk
        </Link>
      </div>
      <p className="mt-6 text-redam">
        Penjaga dan penghuni bergabung lewat tautan atau kode QR dari pengelola kos.{' '}
        <Link href="/status" className="font-semibold text-aksen underline">
          Status sistem
        </Link>
      </p>
    </div>
  );
}
