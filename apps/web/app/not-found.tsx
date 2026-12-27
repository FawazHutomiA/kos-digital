import Link from 'next/link';

export default function TidakDitemukan() {
  return (
    <>
      <h1 className="font-bold text-2xl">Halaman tidak ditemukan</h1>
      <p className="mt-2">
        Alamatnya mungkin salah atau sudah dipindahkan.{' '}
        <Link href="/" className="font-semibold text-aksen underline">
          Kembali ke halaman utama
        </Link>
      </p>
    </>
  );
}
