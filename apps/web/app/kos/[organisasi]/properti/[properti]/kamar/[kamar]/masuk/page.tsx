'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useParams, useRouter } from 'next/navigation';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { bacaPenghuni, IsianDataPenghuni } from '@/komponen/isian-penghuni';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { PemberitahuanData } from '@/komponen/pemberitahuan-data';
import { PesanGalat } from '@/komponen/pesan';
import { PilihPeriode } from '@/komponen/pilih-periode';
import { buatKontrak, type RincianKamar } from '@/lib/api';
import { bacaBulat, bacaRupiah, isianHarga } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useDaftarKontrak, useKamar, useSegarkan } from '@/lib/kos';
import { useKos } from '../../../../../kerangka';
import { usePropertiIni } from '../../../kerangka-properti';

export default function MasukHalaman() {
  const kos = useKos();
  const p = usePropertiIni();
  const { kamar } = useParams<{ kamar: string }>();
  const { data, error } = useKamar(kos.id, kamar);
  return (
    <>
      <Link
        href={`/kos/${kos.id}/properti/${p.id}/kamar/${kamar}`}
        className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
      >
        Kembali ke kamar
      </Link>
      {error && <PesanGalat>{pesanGalat(error)}</PesanGalat>}
      {!data && !error && <Memuat teks="Memuat kamar" />}
      {data && <PenghuniBaru kamar={data} />}
    </>
  );
}

function PenghuniBaru({ kamar }: { kamar: RincianKamar }) {
  const { id: organisasi, nama: namaKos, peran } = useKos();
  const router = useRouter();
  const segarkan = useSegarkan(organisasi);
  const [lama, setLama] = useState('');
  const [mulai, setMulai] = useState(kamar.hari_ini);
  const semua = useDaftarKontrak(organisasi).data ?? [];
  // Satu orang bisa punya beberapa kontrak.
  const pernah = [...new Map(semua.map((k) => [k.penghuni, k.nama]))].sort((a, b) => a[1].localeCompare(b[1], 'id'));
  const owner = peran === 'owner';
  const kirim = useMutation({
    mutationFn: async (f: HTMLFormElement) => {
      const d = isian(f, 'mulai', 'sampai', 'periode', 'tanggal_tagih', 'harga', 'jaminan', 'setuju', 'tagih_sejak');
      const angka = (teks: string, baca: (t: string) => number) => (teks.trim() === '' ? null : baca(teks));
      const body = {
        kamar: kamar.id,
        penghuni: lama || null,
        data_penghuni: lama ? null : bacaPenghuni(f),
        setuju_data: Boolean(d.setuju),
        mulai: d.mulai,
        sampai: d.sampai || null,
        periode_bulan: Number(d.periode),
        tanggal_tagih: angka(d.tanggal_tagih, bacaBulat),
        tagih_sejak: d.tagih_sejak || null,
        harga: angka(d.harga, bacaRupiah),
        jaminan: angka(d.jaminan, bacaRupiah),
      };
      return (await buatKontrak({ ...api, path: { organisasi }, body })).data;
    },
    onSuccess: async ({ id }) => {
      await segarkan();
      router.replace(`/kos/${organisasi}/penghuni/${id}`);
    },
  });
  const galat = (kolom: string) => galatKolom(kirim.error, kolom);
  return (
    <div className="mt-2 grid gap-4">
      {!owner && <p className="text-redam">Usulan ini dikirim ke owner. Penghuni tercatat masuk setelah disetujui.</p>}
      <Formulir
        judul={`${owner ? 'Penghuni baru' : 'Usulan penghuni'} kamar ${kamar.nomor}`}
        teks={owner ? 'Simpan penghuni' : 'Kirim usulan'}
        kirim={kirim}
      >
        {pernah.length > 0 && (
          <Pilihan
            label="Data penghuni"
            value={lama}
            onChange={(e) => setLama(e.target.value)}
            bantuan="Pilih namanya bila orang ini pernah tercatat."
          >
            <option value="">Orang baru</option>
            {pernah.map(([id, nama]) => (
              <option key={id} value={id}>
                {nama}
              </option>
            ))}
          </Pilihan>
        )}
        {!lama && <IsianDataPenghuni galat={kirim.error} />}
        <div className="grid gap-x-4 sm:grid-cols-2">
          <Kolom
            type="date"
            label="Mulai tinggal"
            name="mulai"
            required
            value={mulai}
            onChange={(e) => setMulai(e.target.value)}
            bantuan="Boleh tanggal yang sudah lewat."
            galat={galat('mulai')}
          />
          <Kolom
            type="date"
            label="Sampai (boleh kosong)"
            name="sampai"
            bantuan="Kosongkan bila tanpa batas waktu."
            galat={galat('sampai')}
          />
          <PilihPeriode galat={galat('periode_bulan')} />
          <Kolom
            label="Tanggal jatuh tempo (boleh kosong)"
            name="tanggal_tagih"
            inputMode="numeric"
            autoComplete="off"
            bantuan="1 sampai 31. Bila kosong, sama dengan tanggal mulai."
            galat={galat('tanggal_tagih')}
          />
          {mulai < kamar.hari_ini && (
            <Kolom
              type="date"
              label="Tagih mulai tanggal (boleh kosong)"
              name="tagih_sejak"
              className="sm:col-span-2"
              bantuan="Bila kosong, tagihan dimulai dari periode sekarang. Yang sebelumnya dianggap sudah dibayar."
              galat={galat('tagih_sejak')}
            />
          )}
          {kamar.harga !== null && (
            <>
              <Kolom
                label="Harga per bulan (rupiah)"
                name="harga"
                inputMode="numeric"
                autoComplete="off"
                defaultValue={isianHarga(kamar.harga)}
                bantuan="Tetap sama walaupun harga kamarnya berubah."
                galat={galat('harga')}
              />
              <Kolom
                label="Uang jaminan (rupiah, boleh kosong)"
                name="jaminan"
                inputMode="numeric"
                autoComplete="off"
                galat={galat('jaminan')}
              />
            </>
          )}
        </div>
        {!lama && (
          <div className="mb-5">
            <PemberitahuanData kos={namaKos} />
            <label className="mt-2 flex items-start gap-3 py-2">
              <input
                type="checkbox"
                name="setuju"
                aria-invalid={galat('setuju_data') ? true : undefined}
                className="mt-0.5 size-5 flex-none"
              />
              Penghuni, atau orang tua atau walinya bila di bawah 18 tahun, sudah membaca pemberitahuan ini dan setuju
              datanya disimpan.
            </label>
            {galat('setuju_data') && (
              <p role="alert" className="text-[13px] text-menunggak">
                {galat('setuju_data')}
              </p>
            )}
          </div>
        )}
      </Formulir>
    </div>
  );
}
