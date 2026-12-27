import type { Metadata } from 'next';
import Image from 'next/image';
import Link from 'next/link';
import { KartuPaket } from '@/komponen/kartu-paket';
import { kelasTombol } from '@/komponen/tombol';
import { ISI_SEMUA_PAKET, SEMUA_PAKET } from '@/lib/paket';
import bangunan from './bangunan.webp';

export const metadata: Metadata = {
  description: 'Aplikasi pengelola kos dengan bangunan 3D, tagihan, keluhan, dan asisten yang menjawab dari data kos.',
};

const ISI = [
  {
    judul: 'Klik kamarnya, lihat semuanya',
    teks: 'Bangunan kos tampil dalam 3D. Warna kamar menunjukkan yang menunggak, kosong, atau rusak. Klik satu kamar untuk melihat penghuni, tagihan, dan riwayat setiap barangnya.',
  },
  {
    judul: 'Tagihan jalan sendiri',
    teks: 'Tagihan terbit setiap bulan, denda dihitung otomatis, dan penghuni mengirim bukti transfer dari HP. Anda tinggal mengesahkan, lalu kuitansinya jadi.',
  },
  {
    judul: 'Tahu kapan AC lebih baik diganti',
    teks: 'Setiap servis tercatat di barangnya. Bila biaya servis setahun mulai mendekati harga barang baru, Anda diberi tahu.',
  },
  {
    judul: 'Tanya, dan dijawab dari data kos Anda',
    teks: 'Siapa yang belum bayar bulan ini? Kamar mana yang kosong bulan depan? Asisten menjawab dan menyarankan, tetapi tidak pernah mengubah data.',
  },
  {
    judul: 'Penjaga dan penghuni punya akun sendiri',
    teks: 'Penjaga hanya melihat properti tugasnya, dan nominal bisa disembunyikan. Penghuni melihat tagihannya sendiri dan melaporkan kerusakan dengan foto.',
  },
  {
    judul: 'Pindah dari Excel tanpa mengetik ulang',
    teks: 'Unggah daftar kamar dan penghuni sekaligus. Baris yang salah ditunjukkan sebelum ada yang disimpan.',
  },
];

const TANYA = [
  {
    tanya: 'Apa yang terjadi setelah masa coba habis?',
    jawab:
      'Kos dengan paling banyak 5 kamar tanpa penjaga pindah ke paket Gratis. Kos yang lebih besar memilih paket. Bila tidak memilih, datanya hanya bisa dibaca dan diunduh, tidak dihapus.',
  },
  {
    tanya: 'Bisakah saya membawa data saya pergi?',
    jawab: 'Bisa. Semua data bisa diunduh sebagai file CSV kapan saja di semua paket, juga setelah berhenti.',
  },
  {
    tanya: 'Apakah tim Tom Kos bisa melihat data penghuni saya?',
    jawab:
      'Tidak, kecuali Anda mengizinkan saat butuh bantuan. Izinnya paling lama 3 hari, hanya untuk melihat, dan semua yang dibuka tercatat di halaman Anda.',
  },
];

export default function Beranda() {
  return (
    <div className="grid gap-14 py-4 sm:gap-20 sm:py-8">
      <section className="grid items-center gap-8 lg:grid-cols-[1fr_1.1fr]">
        <div>
          <h1 className="font-extrabold text-3xl leading-tight sm:text-4xl">Lihat, klik, dan tanya kos Anda.</h1>
          <p className="mt-4 text-lg text-redam">
            Tom Kos membantu pemilik, penjaga, dan penghuni mengurus kos dari satu tempat.
          </p>
          <div className="mt-7 flex flex-wrap gap-3">
            <Link href="/daftar" className={kelasTombol('utama')}>
              Coba 30 hari
            </Link>
            <Link href="/masuk" className={kelasTombol()}>
              Masuk
            </Link>
          </div>
          <p className="mt-4 text-redam">
            Tidak perlu kartu atau transfer untuk mencoba. Penjaga dan penghuni bergabung lewat tautan atau kode QR dari
            pengelola kos.
          </p>
        </div>
        <figure>
          <Image
            src={bangunan}
            alt="Bangunan kos tiga lantai dalam 3D. Setiap kamar bernomor dan berwarna menurut status pembayarannya."
            priority
            sizes="(min-width: 1024px) 540px, 100vw"
            className="h-auto w-full rounded-xl border border-garis"
          />
          <figcaption className="mt-2 text-[13px] text-redam">Tampilan bangunan dengan data contoh.</figcaption>
        </figure>
      </section>

      <section aria-labelledby="fitur">
        <h2 id="fitur" className="font-bold text-2xl">
          Yang dikerjakan Tom Kos
        </h2>
        <ul className="mt-6 grid gap-x-10 gap-y-8 sm:grid-cols-2">
          {ISI.map((i) => (
            <li key={i.judul}>
              <h3 className="font-bold text-lg">{i.judul}</h3>
              <p className="mt-1 text-redam">{i.teks}</p>
            </li>
          ))}
        </ul>
      </section>

      <section aria-labelledby="harga" className="scroll-mt-8">
        <h2 id="harga" className="font-bold text-2xl">
          Harga
        </h2>
        <p className="mt-2 max-w-2xl text-redam">
          Dihitung dari jumlah kamar, bukan jumlah pengguna. Semua paket berisi{' '}
          {ISI_SEMUA_PAKET.map((i) => `${i[0]?.toLowerCase()}${i.slice(1)}`).join(', ')}.
        </p>
        <ul className="mt-6 grid gap-4 md:grid-cols-3">
          {SEMUA_PAKET.map((p) => (
            <KartuPaket key={p} paket={p}>
              <Link href="/daftar" className={`${kelasTombol(p === 'pro' ? 'utama' : 'biasa')} w-full`}>
                {p === 'gratis' ? 'Daftar' : 'Coba 30 hari'}
              </Link>
            </KartuPaket>
          ))}
        </ul>
      </section>

      <section aria-labelledby="tanya" className="max-w-2xl">
        <h2 id="tanya" className="font-bold text-2xl">
          Sering ditanyakan
        </h2>
        <dl className="mt-6 grid gap-6">
          {TANYA.map((t) => (
            <div key={t.tanya}>
              <dt className="font-bold">{t.tanya}</dt>
              <dd className="mt-1 text-redam">{t.jawab}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-10 text-redam">
          <Link href="/status" className="font-semibold text-aksen underline">
            Status sistem
          </Link>
        </p>
      </section>
    </div>
  );
}
