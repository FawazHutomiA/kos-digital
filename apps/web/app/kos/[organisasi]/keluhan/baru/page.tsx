'use client';

import { useMutation } from '@tanstack/react-query';
import { useRouter, useSearchParams } from 'next/navigation';
import { Suspense, useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom, KolomTeks, Pilihan } from '@/komponen/kolom';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { buatKeluhan } from '@/lib/api';
import { NAMA_BARANG } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { menempati } from '@/lib/kontrak';
import { useBangunan, useDaftarKeluhan, useDaftarKontrak, useKamar, useProperti, useSegarkan } from '@/lib/kos';
import { useUnggahProperti } from '@/lib/unggah';
import { useKos } from '../../kerangka';

export default function LaporHalaman() {
  return (
    <Suspense fallback={<Memuat teks="Memuat formulir" />}>
      <Lapor />
    </Suspense>
  );
}

function Lapor() {
  const { id: organisasi, peran } = useKos();
  const router = useRouter();
  const cari = useSearchParams();
  // Halaman yang ditinggalkan tetap terpasang. Tanpa ini laporan berikutnya memakai
  // kunci yang sama, dan API menganggapnya kiriman ulang.
  const [ke, setKe] = useState(0);
  const isi = {
    awal: { properti: cari.get('properti'), kamar: cari.get('kamar'), barang: cari.get('barang') },
    onSelesai: (id: string) => {
      setKe((n) => n + 1);
      router.push(`/kos/${organisasi}/keluhan/${id}`);
    },
  };
  const kunci = `${ke}?${cari}`;
  return peran === 'penghuni' ? <LaporPenghuni key={kunci} {...isi} /> : <LaporPengelola key={kunci} {...isi} />;
}

type Awal = { properti: string | null; kamar: string | null; barang: string | null };
type Isi = { awal: Awal; onSelesai: (id: string) => void };

function LaporPenghuni({ awal, onSelesai }: Isi) {
  const { id: organisasi } = useKos();
  const { data, error } = useDaftarKontrak(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat kamar Anda" />;
  const tinggal = data.filter((k) => menempati(k.tahap));
  const kamar = tinggal.find((k) => k.kamar === awal.kamar) ?? tinggal[0];
  if (!kamar) {
    return <Kosong judul="Belum ada kamar">Laporan bisa dikirim selama Anda tercatat menempati kamar.</Kosong>;
  }
  const properti = [...new Map(tinggal.map((k) => [k.properti, { id: k.properti, nama: `Kos kamar ${k.nomor}` }]))];
  return (
    <FormulirLapor
      properti={properti.map(([, p]) => p)}
      awal={{ ...awal, properti: kamar.properti, kamar: kamar.kamar }}
      onSelesai={onSelesai}
    />
  );
}

function LaporPengelola({ awal, onSelesai }: Isi) {
  const { data, error } = useProperti(useKos().id);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat properti" />;
  if (data.length === 0) return <Kosong judul="Belum ada properti">Laporan selalu untuk satu properti.</Kosong>;
  return <FormulirLapor properti={data} awal={awal} onSelesai={onSelesai} />;
}

function FormulirLapor({ properti, awal, onSelesai }: Isi & { properti: { id: string; nama: string }[] }) {
  const { id: organisasi } = useKos();
  const [kunci] = useState(() => crypto.randomUUID());
  const [tempat, setTempat] = useState(() => properti.find((p) => p.id === awal.properti)?.id ?? properti[0]?.id ?? '');
  const [kamar, setKamar] = useState(awal.kamar ?? '');
  const bangunan = useBangunan(organisasi, tempat);
  const daftar = useDaftarKeluhan(organisasi);
  const unggah = useUnggahProperti(organisasi, tempat);
  const segarkan = useSegarkan(organisasi);
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => {
      const { isi, barang } = isian(f, 'isi', 'barang');
      const foto = await unggah(f, 'foto');
      const body = { kunci, properti: tempat, kamar: kamar || null, barang: barang || null, isi, foto };
      return (await buatKeluhan({ ...api, path: { organisasi }, body })).data;
    },
    onSuccess: async ({ id }) => {
      await segarkan();
      onSelesai(id);
    },
  });
  if (bangunan.error) return <PesanGalat>{pesanGalat(bangunan.error)}</PesanGalat>;
  // Kamar orang lain tidak bernomor di jawaban untuk penghuni.
  const pilihanKamar = bangunan.data?.kamar.filter((k) => !k.diarsipkan && k.nomor) ?? [];
  const terpilih = pilihanKamar.some((k) => k.id === kamar) ? kamar : '';
  return (
    <Formulir judul="Laporkan masalah" teks="Kirim laporan" kirim={kirim}>
      {properti.length > 1 && (
        <Pilihan
          label="Properti"
          value={tempat}
          onChange={(e) => {
            setTempat(e.target.value);
            setKamar('');
          }}
        >
          {properti.map((p) => (
            <option key={p.id} value={p.id}>
              {p.nama}
            </option>
          ))}
        </Pilihan>
      )}
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Pilihan
          label="Tempat"
          value={terpilih}
          disabled={!bangunan.data}
          onChange={(e) => setKamar(e.target.value)}
          galat={galatKolom(kirim.error, 'kamar')}
        >
          <option value="">Area bersama</option>
          {pilihanKamar.map((k) => (
            <option key={k.id} value={k.id}>
              Kamar {k.nomor}
            </option>
          ))}
        </Pilihan>
        {terpilih && <PilihBarang key={terpilih} kamar={terpilih} awal={awal.barang} />}
      </div>
      <KolomTeks
        label="Masalahnya"
        name="isi"
        required
        maxLength={1000}
        bantuan="Contoh: AC menetes sejak semalam."
        galat={galatKolom(kirim.error, 'isi')}
      />
      {daftar.data?.bisa_unggah && (
        <Kolom
          type="file"
          label="Foto (boleh kosong)"
          name="foto"
          accept="image/*,application/pdf"
          multiple
          className="[&_input]:py-2"
          bantuan="Paling banyak 3."
          galat={galatKolom(kirim.error, 'foto') ?? galatKolom(kirim.error, 'berkas')}
        />
      )}
    </Formulir>
  );
}

function PilihBarang({ kamar, awal }: { kamar: string; awal: string | null }) {
  const { data } = useKamar(useKos().id, kamar);
  const barang = data?.barang.filter((b) => b.dilepas === null) ?? [];
  // Pilihan awalnya baru bisa dipasang setelah daftarnya ada.
  return (
    <Pilihan key={barang.length} label="Barang" name="barang" defaultValue={awal ?? ''}>
      <option value="">Bukan barang</option>
      {barang.map((b) => (
        <option key={b.id} value={b.id}>
          {NAMA_BARANG[b.jenis]}
        </option>
      ))}
    </Pilihan>
  );
}
