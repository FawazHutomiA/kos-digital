'use client';

import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom, KolomTeks, Pilihan } from '@/komponen/kolom';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { buatPengumuman, type Pengumuman, type Properti, tarikPengumuman } from '@/lib/api';
import { waktuSingkat } from '@/lib/format';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useDaftarPengumuman, useProperti, useSegarkan, useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';

export default function PengumumanHalaman() {
  const { id: organisasi, peran } = useKos();
  const [tulis, setTulis] = useState(false);
  const { data, error } = useDaftarPengumuman(organisasi);
  const pengelola = peran !== 'penghuni';
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat pengumuman" />;
  return (
    <section aria-label="Pengumuman" className="grid gap-5">
      {pengelola &&
        (tulis ? (
          <Tulis onTutup={() => setTulis(false)} />
        ) : (
          <Tombol ragam="utama" className="justify-self-start" onClick={() => setTulis(true)}>
            Buat pengumuman
          </Tombol>
        ))}
      {data.length === 0 ? (
        <Kosong judul="Belum ada pengumuman">
          {pengelola
            ? 'Kabar seperti air mati atau jadwal bersih-bersih dikirim ke semua penghuni satu properti.'
            : 'Kabar dari pemilik dan penjaga kos muncul di sini.'}
        </Kosong>
      ) : (
        <ul className="grid gap-3">
          {data.map((p) => (
            <Satu key={p.id} pengumuman={p} />
          ))}
        </ul>
      )}
    </section>
  );
}

function Satu({ pengumuman: p }: { pengumuman: Pengumuman }) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const tarik = useMutation({
    mutationFn: () => tarikPengumuman({ ...api, path: { organisasi, pengumuman: p.id } }),
    onSuccess: segarkan,
  });
  return (
    <li className="grid gap-2 rounded-xl border border-garis bg-kertas px-5 py-4">
      <h2 className="break-words font-bold text-lg">{p.judul}</h2>
      <p className="whitespace-pre-line break-words">{p.isi}</p>
      <p className="text-redam">
        {p.nama_properti} · {p.pembuat}, {waktuSingkat(p.dibuat_pada)}
      </p>
      {p.penerima !== null && (
        <p className="text-redam">
          {p.penerima === 0
            ? 'Belum ada penghuni yang punya akun saat ini diumumkan'
            : `Dibaca ${p.dibaca} dari ${p.penerima} penghuni`}
        </p>
      )}
      {tarik.error && <PesanGalat>{pesanGalat(tarik.error)}</PesanGalat>}
      {p.bisa_ditarik && (
        <div>
          <Konfirmasi
            tombol="Tarik pengumuman"
            judul="Tarik pengumuman ini?"
            sibuk={tarik.isPending}
            onSetuju={() => tarik.mutate()}
          >
            “{p.judul}” hilang dari halaman dan kotak masuk penghuni. Pemberitahuan dan email yang sudah terkirim tidak
            bisa ditarik.
          </Konfirmasi>
        </div>
      )}
    </li>
  );
}

function Tulis({ onTutup }: { onTutup: () => void }) {
  const { id: organisasi, peran } = useKos();
  const { data: properti, error } = useProperti(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!properti) return <Memuat teks="Memuat properti" />;
  if (properti.length === 0) {
    return (
      <Kosong judul="Belum ada properti">
        {peran === 'owner'
          ? 'Pengumuman dikirim ke penghuni satu properti. Tambahkan propertinya dulu.'
          : 'Owner belum menugaskan properti kepada Anda.'}
      </Kosong>
    );
  }
  return <FormulirTulis properti={properti} onTutup={onTutup} />;
}

function FormulirTulis({ properti, onTutup }: { properti: Properti[]; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const [kunci] = useState(() => crypto.randomUUID());
  const ubah = useUbah(
    organisasi,
    (f) => {
      const body = { kunci, ...isian(f, 'properti', 'judul', 'isi') };
      return buatPengumuman({ ...api, path: { organisasi }, body });
    },
    onTutup,
  );
  return (
    <Formulir judul="Buat pengumuman" teks="Kirim ke penghuni" kirim={ubah} onTutup={onTutup}>
      <Pilihan label="Untuk penghuni di" name="properti">
        {properti.map((p) => (
          <option key={p.id} value={p.id}>
            {p.nama}
          </option>
        ))}
      </Pilihan>
      <Kolom
        label="Judul"
        name="judul"
        autoComplete="off"
        maxLength={100}
        bantuan="Contoh: Air mati besok pagi"
        galat={galatKolom(ubah.error, 'judul')}
      />
      <KolomTeks label="Isi" name="isi" rows={4} maxLength={1000} galat={galatKolom(ubah.error, 'isi')} />
    </Formulir>
  );
}
