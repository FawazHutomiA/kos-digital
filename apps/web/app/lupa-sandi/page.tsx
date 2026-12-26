import type { Metadata } from 'next';
import Link from 'next/link';
import { HalamanKecil } from '@/komponen/halaman-kecil';

export const metadata: Metadata = { title: 'Lupa kata sandi' };

export default function LupaSandi() {
  return (
    <HalamanKecil judul="Lupa kata sandi">
      <h2 className="font-bold">Penjaga dan penghuni</h2>
      <p className="mt-1">Minta tautan kata sandi baru kepada owner kos Anda. Owner membuatnya dari halaman Anggota.</p>
      <h2 className="mt-5 font-bold">Owner</h2>
      <p className="mt-1">
        Hubungi admin Tom Kos untuk mendapatkan tautan kata sandi baru. Pengiriman otomatis lewat email belum tersedia.
      </p>
      <p className="mt-5">
        <Link href="/masuk" className="font-semibold text-aksen underline">
          Kembali ke halaman masuk
        </Link>
      </p>
    </HalamanKecil>
  );
}
