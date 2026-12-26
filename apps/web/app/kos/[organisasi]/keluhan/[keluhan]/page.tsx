'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { KolomTeks } from '@/komponen/kolom';
import { Lencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { type Langkah, langkahKeluhan, type RincianKeluhan } from '@/lib/api';
import { NAMA_BARANG } from '@/lib/bangunan';
import { alamatPilihan } from '@/lib/denah';
import { waktuWib } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useKeluhan, useSegarkan, useUbah } from '@/lib/kos';
import { useKos } from '../../kerangka';
import { letakKeluhan } from '../daftar';
import { DaftarServis, FormulirServis } from '../servis';

export default function RincianHalaman() {
  const { id: organisasi } = useKos();
  const { keluhan } = useParams<{ keluhan: string }>();
  const { data, error } = useKeluhan(organisasi, keluhan);
  return (
    <>
      <Link
        href={`/kos/${organisasi}/keluhan`}
        className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
      >
        Semua keluhan
      </Link>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat keluhan" />}
      {data && <Rincian key={data.keluhan.id} rincian={data} />}
    </>
  );
}

function Rincian({ rincian: r }: { rincian: RincianKeluhan }) {
  const { id: organisasi, peran } = useKos();
  const k = r.keluhan;
  return (
    <div className="grid max-w-2xl gap-8">
      <div className="grid gap-3">
        <h2 className="font-bold text-xl">{k.jenis ? NAMA_BARANG[k.jenis] : 'Keluhan'}</h2>
        <p className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <Lencana ragam={`keluhan_${k.status}`} />
          {letakKeluhan(k)}
        </p>
        <p className="whitespace-pre-line break-words">{k.isi}</p>
        <p className="text-redam">
          Dilaporkan {k.pelapor}, {waktuWib(k.dibuat_pada)}
        </p>
        <div className="flex flex-wrap gap-4">
          {k.foto.map((f, i) => (
            <a
              key={f}
              href={`/api/v1/organisasi/${organisasi}/keluhan/${k.id}/foto/${f}`}
              target="_blank"
              rel="noreferrer"
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              Lihat foto {k.foto.length > 1 && i + 1}
            </a>
          ))}
          {k.kamar && (
            <Link
              href={`/kos/${organisasi}/properti/${k.properti}/bangunan${alamatPilihan({ kamar: k.kamar, barang: k.jenis ?? undefined })}`}
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              Lihat di bangunan 3D
            </Link>
          )}
        </div>
      </div>
      <Tindakan rincian={r} />
      {peran !== 'penghuni' && <Servis rincian={r} />}
      <section aria-label="Perjalanan">
        <h3 className="mb-3 font-bold text-lg">Perjalanan</h3>
        <ol className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
          {r.riwayat.map((l) => (
            <li key={l.waktu} className="py-3">
              <Lencana ragam={`keluhan_${l.status}`} />
              {l.catatan && <p className="mt-1 whitespace-pre-line break-words">{l.catatan}</p>}
              <p className="text-redam">
                {l.pelaku}, {waktuWib(l.waktu)}
              </p>
            </li>
          ))}
        </ol>
      </section>
    </div>
  );
}

function Tindakan({ rincian: { keluhan: k } }: { rincian: RincianKeluhan }) {
  const { id: organisasi } = useKos();
  const [buka, setBuka] = useState<'selesaikan' | 'buka_lagi' | null>(null);
  const segarkan = useSegarkan(organisasi);
  const kirim = (langkah: Langkah, catatan: string | null) =>
    langkahKeluhan({ ...api, path: { organisasi, keluhan: k.id }, body: { langkah, catatan } });
  const langsung = useMutation({
    mutationFn: (langkah: Langkah) => kirim(langkah, null),
    // Bila orang lain lebih dulu mengubahnya, yang tampil harus keadaan terbaru.
    onSettled: segarkan,
  });
  const boleh = (l: Langkah) => k.langkah.includes(l);
  // Setelah langkahnya diambil, formulirnya tidak berlaku lagi.
  if (buka && boleh(buka)) {
    return (
      <Penutup
        key={buka}
        bukaLagi={buka === 'buka_lagi'}
        kirim={(catatan) => kirim(buka, catatan)}
        onTutup={() => setBuka(null)}
      />
    );
  }
  if (k.langkah.length === 0) return null;
  return (
    <div className="grid gap-3">
      {langsung.error && <PesanGalat>{pesanGalat(langsung.error)}</PesanGalat>}
      {k.status === 'menunggu_konfirmasi' && k.laporan_saya && (
        <p className="font-semibold">Masalahnya sudah dikerjakan. Apakah sudah beres?</p>
      )}
      {k.status === 'menunggu_konfirmasi' && !boleh('tutup') && (
        <p className="text-redam">Menunggu {k.pelapor} memastikan. Bila 3 hari tidak dijawab, Anda bisa menutupnya.</p>
      )}
      <div className="flex flex-wrap gap-3">
        {boleh('kerjakan') && (
          <Tombol ragam="utama" sibuk={langsung.isPending} onClick={() => langsung.mutate('kerjakan')}>
            Mulai kerjakan
          </Tombol>
        )}
        {boleh('selesaikan') && <Tombol onClick={() => setBuka('selesaikan')}>Sudah dibereskan</Tombol>}
        {boleh('tutup') && !boleh('selesaikan') && (
          <Tombol
            ragam={k.status === 'menunggu_konfirmasi' ? 'utama' : 'biasa'}
            sibuk={langsung.isPending}
            onClick={() => langsung.mutate('tutup')}
          >
            {k.laporan_saya ? 'Ya, sudah beres' : 'Tutup keluhan'}
          </Tombol>
        )}
        {boleh('buka_lagi') && (
          <Tombol onClick={() => setBuka('buka_lagi')}>{k.status === 'selesai' ? 'Buka lagi' : 'Belum beres'}</Tombol>
        )}
      </div>
    </div>
  );
}

function Penutup({
  bukaLagi,
  kirim,
  onTutup,
}: {
  bukaLagi: boolean;
  kirim: (catatan: string) => Promise<unknown>;
  onTutup: () => void;
}) {
  const ubah = useUbah(useKos().id, (f) => kirim(isian(f, 'catatan').catatan), onTutup);
  return (
    <Formulir
      judul={bukaLagi ? 'Belum beres' : 'Sudah dibereskan'}
      teks={bukaLagi ? 'Buka lagi keluhan' : 'Simpan'}
      kirim={ubah}
      onTutup={onTutup}
    >
      <KolomTeks
        label={bukaLagi ? 'Apa yang belum beres' : 'Catatan (boleh kosong)'}
        name="catatan"
        maxLength={500}
        bantuan={bukaLagi ? undefined : 'Terlihat oleh pelapor. Contoh: selang AC diganti.'}
        galat={galatKolom(ubah.error, 'catatan')}
      />
    </Formulir>
  );
}

function Servis({ rincian: r }: { rincian: RincianKeluhan }) {
  const [buka, setBuka] = useState(false);
  const k = r.keluhan;
  if (!k.barang || !k.jenis) return null;
  return (
    <section aria-label="Servis" className="grid gap-3">
      <h3 className="font-bold text-lg">Servis</h3>
      {r.servis.length === 0 && !buka && <p className="text-redam">Belum ada servis yang dicatat.</p>}
      {r.servis.length > 0 && (
        <div className="rounded-xl border border-garis bg-kertas px-5 py-2">
          <DaftarServis servis={r.servis} />
        </div>
      )}
      {buka ? (
        <FormulirServis
          judul={`Servis ${NAMA_BARANG[k.jenis]}`}
          properti={k.properti}
          barang={k.barang}
          keluhan={k.id}
          hariIni={r.hari_ini}
          bisaUnggah={r.bisa_unggah}
          onTutup={() => setBuka(false)}
        />
      ) : (
        <Tombol className="justify-self-start" onClick={() => setBuka(true)}>
          Catat servis
        </Tombol>
      )}
    </section>
  );
}
