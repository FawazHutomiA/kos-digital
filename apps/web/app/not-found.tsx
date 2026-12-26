import Link from 'next/link';
import { Kosong } from '@/komponen/pesan';

export default function TidakDitemukan() {
  return (
    <Kosong judul="Halaman tidak ditemukan">
      Alamatnya mungkin salah atau sudah dipindahkan.{' '}
      <Link href="/" className="font-semibold text-aksen underline">
        Kembali ke halaman utama
      </Link>
    </Kosong>
  );
}
