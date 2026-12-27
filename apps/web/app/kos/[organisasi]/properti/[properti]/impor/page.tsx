'use client';

import { useMutation } from '@tanstack/react-query';
import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import { Kolom } from '@/komponen/kolom';
import { PemberitahuanData } from '@/komponen/pemberitahuan-data';
import { PesanGalat } from '@/komponen/pesan';
import { KepalaBaris, Sel, Tabel } from '@/komponen/tabel';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import { type HasilImpor, imporData } from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { api, galatKolom, galatUmum } from '@/lib/klien';
import { useSegarkan } from '@/lib/kos';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';

type Pratinjau = { isi: Blob; hasil: HasilImpor };

export default function ImporHalaman() {
  const { id: organisasi } = useKos();
  const p = usePropertiIni();
  const [pratinjau, setPratinjau] = useState<Pratinjau | null>(null);
  const path = { organisasi, properti: p.id };
  const periksa = useMutation({
    mutationFn: async (f: HTMLFormElement): Promise<Pratinjau> => {
      const berkas = new FormData(f).get('berkas');
      // Isinya disalin, supaya yang disimpan nanti sama persis dengan yang diperiksa sekarang.
      const isi = new Blob(berkas instanceof File ? [await berkas.arrayBuffer()] : []);
      const { data } = await imporData({ ...api, path, query: { simpan: false, setuju_data: false }, body: isi });
      return { isi, hasil: data };
    },
    onMutate: () => setPratinjau(null),
    onSuccess: setPratinjau,
  });
  const pangkal = `/kos/${organisasi}/properti/${p.id}`;
  if (pratinjau?.hasil.tersimpan) {
    return <Selesai hasil={pratinjau.hasil} pangkal={pangkal} onLagi={() => setPratinjau(null)} />;
  }
  const umum = galatUmum(periksa.error);
  return (
    <div className="grid gap-6">
      <form
        noValidate
        className="max-w-xl"
        onSubmit={(e) => {
          e.preventDefault();
          periksa.mutate(e.currentTarget);
        }}
      >
        <h3 className="font-bold text-lg">Impor kamar dan penghuni</h3>
        <ol className="mt-2 mb-4 list-decimal space-y-1 pl-5">
          <li>
            <a href="/contoh-impor.csv" download className="font-semibold text-aksen underline">
              Unduh contoh file
            </a>
            , lalu buka di Excel atau Google Sheets.
          </li>
          <li>Ganti isinya dengan data kos Anda. Satu baris untuk satu kamar.</li>
          <li>Pilih filenya di sini. Belum ada yang disimpan sebelum Anda menyetujuinya.</li>
        </ol>
        <details className="mb-4">
          <summary className="flex min-h-11 cursor-pointer items-center font-semibold text-aksen underline">
            Penjelasan kolom
          </summary>
          <PenjelasanKolom tipe={p.tipe.map((t) => t.nama)} />
        </details>
        {umum && <PesanGalat>{umum}</PesanGalat>}
        <Kolom
          type="file"
          label="File CSV atau Excel (.xlsx)"
          name="berkas"
          accept=".csv,.xlsx,text/csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
          className="[&_input]:py-2"
          bantuan="Paling besar 1 MB"
          galat={galatKolom(periksa.error, 'berkas')}
          onChange={() => {
            periksa.reset();
            setPratinjau(null);
          }}
        />
        <Tombol type="submit" ragam="utama" sibuk={periksa.isPending}>
          Periksa file
        </Tombol>
      </form>
      {pratinjau && (
        <HasilPeriksa pratinjau={pratinjau} onHasil={(hasil) => setPratinjau({ isi: pratinjau.isi, hasil })} />
      )}
    </div>
  );
}

function PenjelasanKolom({ tipe }: { tipe: string[] }) {
  return (
    <dl className="grid gap-3 [&_dt]:font-semibold">
      <div>
        <dt>Nomor kamar</dt>
        <dd>Satu-satunya kolom yang wajib ada. Kamar yang belum tercatat akan dibuat.</dd>
      </div>
      <div>
        <dt>Lantai, Tipe kamar, Harga kamar</dt>
        <dd>
          {tipe.length > 0 ? `Tipe yang ada: ${tipe.join(', ')}. ` : 'Buat tipe kamarnya dulu. '}
          Harga boleh kosong, dan akan mengikuti tipenya.
        </dd>
      </div>
      <div>
        <dt>Nama penghuni, Nomor HP, Mulai tinggal</dt>
        <dd>
          Kosongkan ketiganya bila kamarnya kosong. Nama wali dan Nomor HP wali diisi bila penghuni di bawah 18 tahun.
        </dd>
      </div>
      <div>
        <dt>Sampai, Periode bayar, Tanggal jatuh tempo, Harga sewa, Uang jaminan</dt>
        <dd>
          Boleh kosong. Artinya tanpa batas waktu, dibayar tiap bulan, jatuh tempo sesuai tanggal mulai, harga sama
          dengan kamarnya, dan tanpa jaminan.
        </dd>
      </div>
      <div>
        <dt>Tagih sejak</dt>
        <dd>Bila kosong, tagihan dimulai dari periode sekarang. Yang sebelumnya dianggap sudah dibayar.</dd>
      </div>
    </dl>
  );
}

function HasilPeriksa({
  pratinjau: { isi, hasil },
  onHasil,
}: {
  pratinjau: Pratinjau;
  onHasil: (h: HasilImpor) => void;
}) {
  const judul = useRef<HTMLHeadingElement>(null);
  // Di ponsel hasilnya berada di bawah layar.
  // biome-ignore lint/correctness/useExhaustiveDependencies: setiap hasil baru dibacakan lagi.
  useEffect(() => judul.current?.focus(), [hasil]);
  const salah = hasil.baris.filter((b) => b.galat.length > 0);
  const adaBaru = hasil.kamar_baru + hasil.penghuni_baru > 0;
  return (
    <section aria-label="Hasil pemeriksaan" className="grid min-w-0 gap-4">
      <h3 ref={judul} tabIndex={-1} className="font-bold text-lg">
        {salah.length > 0
          ? `${salah.length} dari ${hasil.baris.length} baris perlu diperbaiki`
          : `${hasil.baris.length} baris sudah benar`}
      </h3>
      {hasil.kolom_dilewati.length > 0 && (
        <p className="break-words">
          Kolom yang tidak dikenal dan tidak ikut disimpan: <strong>{hasil.kolom_dilewati.join(', ')}</strong>
        </p>
      )}
      {salah.length > 0 && (
        <>
          <p>Belum ada yang disimpan. Perbaiki baris ini di file Anda, simpan, lalu pilih filenya lagi.</p>
          <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
            {salah.map((b) => (
              <li key={b.baris} className="py-3">
                <p className="break-words font-semibold">
                  Baris {b.baris}
                  {b.nomor && `, kamar ${b.nomor}`}
                </p>
                <ul>
                  {b.galat.map((g) => (
                    <li key={`${g.kolom}${g.pesan}`} className="break-words">
                      <span className="text-menunggak">{g.kolom}:</span> {g.pesan}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </>
      )}
      {salah.length === 0 && !adaBaru && (
        <p>Semua kamar di file ini sudah tercatat, jadi tidak ada yang perlu disimpan.</p>
      )}
      {salah.length === 0 && adaBaru && (
        <>
          <p>
            Akan disimpan: <strong>{hasil.kamar_baru} kamar baru</strong> dan{' '}
            <strong>{hasil.penghuni_baru} penghuni</strong>.
          </p>
          <TabelBaris hasil={hasil} />
          <Simpan isi={isi} hasil={hasil} onHasil={onHasil} />
        </>
      )}
    </section>
  );
}

function TabelBaris({ hasil }: { hasil: HasilImpor }) {
  return (
    <Tabel
      judul="Data yang akan disimpan"
      kolom={['Kamar', 'Penghuni', 'Mulai', 'Tagihan pertama', 'Harga sewa', 'Jaminan']}
      angka={[4, 5]}
    >
      {hasil.baris.map(({ baris, nomor, kamar_baru, penghuni: h }) => (
        <tr key={baris}>
          <KepalaBaris>
            {nomor}
            <span className="block font-normal text-redam">{kamar_baru ? 'Kamar baru' : 'Sudah tercatat'}</span>
          </KepalaBaris>
          {h ? (
            <>
              <Sel>
                <span className="block min-w-32 break-words">{h.nama}</span>
                {h.sudah_tercatat && <span className="block text-redam">Orangnya sudah tercatat</span>}
              </Sel>
              <Sel>
                <span className="whitespace-nowrap">{tanggal(h.mulai)}</span>
              </Sel>
              <Sel>
                <span className="whitespace-nowrap">{tanggal(h.tagih_sejak)}</span>
              </Sel>
              <Sel angka>
                {rupiah(h.harga)}
                <span className="block text-redam">
                  {h.periode_bulan === 1 ? 'dibayar tiap bulan' : `dibayar tiap ${h.periode_bulan} bulan`}
                </span>
              </Sel>
              <Sel angka>{h.jaminan > 0 ? rupiah(h.jaminan) : 'Tidak ada'}</Sel>
            </>
          ) : (
            <td colSpan={5} className="px-4 py-3 text-redam">
              Kosong
            </td>
          )}
        </tr>
      ))}
    </Tabel>
  );
}

function Simpan({ isi, hasil, onHasil }: { isi: Blob; hasil: HasilImpor; onHasil: (h: HasilImpor) => void }) {
  const { id: organisasi, nama } = useKos();
  const p = usePropertiIni();
  const segarkan = useSegarkan(organisasi);
  const [setuju, setSetuju] = useState(false);
  const simpan = useMutation({
    mutationFn: async () => {
      const path = { organisasi, properti: p.id };
      return (await imporData({ ...api, path, query: { simpan: true, setuju_data: setuju }, body: isi })).data;
    },
    // Bisa saja kamarnya sudah terisi sejak diperiksa. Hasilnya lalu menyebut baris yang salah.
    onSuccess: async (baru) => {
      if (baru.tersimpan) await segarkan();
      onHasil(baru);
    },
  });
  const galatSetuju = galatKolom(simpan.error, 'setuju_data');
  const umum = galatUmum(simpan.error) ?? galatKolom(simpan.error, 'berkas');
  return (
    <form
      noValidate
      className="grid max-w-xl gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        simpan.mutate();
      }}
    >
      {hasil.penghuni_baru > 0 && (
        <div>
          <PemberitahuanData kos={nama} />
          <label className="mt-2 flex items-start gap-3 py-2">
            <input
              type="checkbox"
              checked={setuju}
              onChange={(e) => setSetuju(e.target.checked)}
              aria-invalid={galatSetuju ? true : undefined}
              className="mt-0.5 size-5 flex-none"
            />
            Semua penghuni di file ini, atau orang tua atau walinya bila di bawah 18 tahun, sudah membaca pemberitahuan
            ini dan setuju datanya disimpan.
          </label>
          {galatSetuju && (
            <p role="alert" className="text-[13px] text-menunggak">
              {galatSetuju}
            </p>
          )}
        </div>
      )}
      {umum && <PesanGalat>{umum}</PesanGalat>}
      <Tombol type="submit" ragam="utama" sibuk={simpan.isPending} className="justify-self-start">
        Simpan semuanya
      </Tombol>
    </form>
  );
}

function Selesai({ hasil, pangkal, onLagi }: { hasil: HasilImpor; pangkal: string; onLagi: () => void }) {
  const judul = useRef<HTMLHeadingElement>(null);
  useEffect(() => judul.current?.focus(), []);
  return (
    <div className="grid gap-4">
      <div>
        <h3 ref={judul} tabIndex={-1} className="font-bold text-lg">
          Data sudah disimpan
        </h3>
        <p>
          {hasil.kamar_baru} kamar baru dan {hasil.penghuni_baru} penghuni. Tagihannya sudah dibuat.
        </p>
      </div>
      <div className="flex flex-wrap gap-3">
        <Link href={pangkal} className={kelasTombol('utama')}>
          Lihat kamar
        </Link>
        <Tombol onClick={onLagi}>Impor file lain</Tombol>
      </div>
    </div>
  );
}
