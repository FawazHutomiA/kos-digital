'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { Memuat } from '@/komponen/halaman-kecil';
import { Ikon, type NamaIkon } from '@/komponen/ikon';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { type JenisNotifikasi, type Notifikasi, tandaiDibaca } from '@/lib/api';
import { waktuSingkat } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { useKotakMasuk, useSegarkanKotak } from '@/lib/kos';
import { useKos } from '../kerangka';

const IKON: Record<JenisNotifikasi, NamaIkon> = {
  tagihan: 'tagihan',
  pembayaran: 'centang',
  keluhan: 'kunciPas',
  pengumuman: 'pengumuman',
  langganan: 'kalender',
  data_pribadi: 'orang',
};

export default function KotakMasukHalaman() {
  const { id: organisasi } = useKos();
  const { data, error } = useKotakMasuk(organisasi);
  const segarkan = useSegarkanKotak(organisasi);
  const tandai = useMutation({
    mutationFn: () => tandaiDibaca({ ...api, path: { organisasi }, body: { tujuan: null } }),
    onSuccess: segarkan,
  });
  return (
    <section aria-label="Kotak masuk" className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-bold text-xl">Kotak masuk</h2>
        {(data?.belum_dibaca ?? 0) > 0 && (
          <Tombol sibuk={tandai.isPending} onClick={() => tandai.mutate()}>
            Tandai semua dibaca
          </Tombol>
        )}
      </div>
      {tandai.error && <PesanGalat>{pesanGalat(tandai.error)}</PesanGalat>}
      {error && !data && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat kotak masuk" />}
      {data?.notifikasi.length === 0 && (
        <Kosong judul="Belum ada kabar">Kabar tentang tagihan, keluhan, dan pengumuman masuk ke sini.</Kosong>
      )}
      {data && data.notifikasi.length > 0 && (
        <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
          {data.notifikasi.map((n) => (
            <Satu key={n.id} organisasi={organisasi} kabar={n} />
          ))}
        </ul>
      )}
    </section>
  );
}

function Satu({ organisasi, kabar: n }: { organisasi: string; kabar: Notifikasi }) {
  return (
    <li>
      <Link href={`/kos/${organisasi}${n.tujuan}`} className="flex gap-3 px-5 py-4 hover:bg-latar">
        <span className={`pt-0.5 ${n.dibaca ? 'text-redam' : 'text-aksen'}`}>
          <Ikon nama={IKON[n.jenis]} />
        </span>
        <span className="min-w-0 flex-1">
          <span className={`block break-words ${n.dibaca ? '' : 'font-bold'}`}>{n.judul}</span>
          <span className="line-clamp-2 break-words text-redam">{n.isi}</span>
          <span className="block text-[13px] text-redam">
            {waktuSingkat(n.dibuat_pada)}
            {!n.dibaca && <strong className="text-aksen"> · Baru</strong>}
          </span>
        </span>
      </Link>
    </li>
  );
}
