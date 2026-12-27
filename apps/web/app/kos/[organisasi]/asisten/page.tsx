'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { type PertanyaanCepat, tanyaCepat } from '@/lib/api';
import { type Pesan, riwayat, tanyakan, terapkan } from '@/lib/asisten';
import { api, pesanGalat } from '@/lib/klien';
import { kunciAi, useKeadaanAi } from '@/lib/kos';
import { useKos } from '../kerangka';
import { Gelembung } from './gelembung';
import { MatikanAi, Persetujuan } from './persetujuan';

export default function AsistenHalaman() {
  const { id: organisasi, peran } = useKos();
  const { data: ai, error } = useKeadaanAi(organisasi);
  const { pesan, sibuk, tanya, cepat, berhenti, kosongkan } = usePercakapan(organisasi);
  if (error && !ai) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!ai) return <Memuat teks="Memuat asisten" />;
  const siap = ai.tersedia && ai.aktif;
  const sisa = Math.max(0, ai.kuota - ai.terpakai);
  return (
    <section aria-label="Asisten" className="mx-auto grid max-w-3xl gap-5">
      <div className="flex min-h-11 flex-wrap items-center justify-between gap-3">
        <h2 className="font-bold text-xl">Asisten</h2>
        {pesan.length > 0 && !sibuk && <Tombol onClick={kosongkan}>Hapus percakapan</Tombol>}
      </div>
      {pesan.length === 0 ? (
        <p className="text-redam">
          {siap
            ? 'Tanyakan apa saja tentang kos ini. Asisten hanya membaca dan menyarankan, tidak pernah mengubah data.'
            : 'Pilih pertanyaan di bawah. Jawabannya langsung dari data kos ini, tanpa AI.'}
        </p>
      ) : (
        <ol role="log" aria-label="Percakapan" aria-busy={sibuk} className="grid gap-4">
          {pesan.map((p) => (
            <Gelembung key={p.id} pesan={p} />
          ))}
        </ol>
      )}
      {siap && ai.gratis && (
        <p className="rounded-lg border border-garis bg-kertas px-4 py-3">
          <strong>Masa uji.</strong> Asisten memakai versi gratis Google Gemini. Google memakai isinya untuk
          mengembangkan produknya dan petugasnya bisa membacanya, jadi jangan menulis data pribadi.
        </p>
      )}
      <PilihanCepat pilihan={ai.cepat} sibuk={sibuk} onPilih={cepat} />
      {siap ? (
        <>
          <Penulis sibuk={sibuk} habis={sisa === 0} onKirim={tanya} onBerhenti={berhenti} />
          <p className="text-[13px] text-redam">
            Jawaban AI bisa salah. Cocokkan dengan datanya sebelum mengambil keputusan. Sisa kuota kos ini {sisa} dari{' '}
            {ai.kuota} pertanyaan bulan ini. Pertanyaan cepat tidak memakai kuota.
          </p>
        </>
      ) : (
        <BelumSiap tersedia={ai.tersedia} gratis={ai.gratis} owner={peran === 'owner'} />
      )}
      {peran === 'owner' && ai.aktif && <MatikanAi ai={ai} />}
    </section>
  );
}

function BelumSiap({ tersedia, gratis, owner }: { tersedia: boolean; gratis: boolean; owner: boolean }) {
  if (tersedia && owner) return <Persetujuan gratis={gratis} />;
  return (
    <p className="rounded-lg border border-garis border-dashed bg-kertas px-5 py-4 text-redam">
      {tersedia
        ? 'Untuk menulis pertanyaan sendiri, owner perlu menyalakan asisten AI dulu.'
        : 'Pertanyaan bebas belum tersedia. Pertanyaan cepat di atas tetap bisa dipakai.'}
    </p>
  );
}

function PilihanCepat({
  pilihan,
  sibuk,
  onPilih,
}: {
  pilihan: PertanyaanCepat[];
  sibuk: boolean;
  onPilih: (p: PertanyaanCepat) => void;
}) {
  return (
    <ul aria-label="Pertanyaan cepat" className="flex flex-wrap gap-2">
      {pilihan.map((p) => (
        <li key={p.kode}>
          <Tombol disabled={sibuk} onClick={() => onPilih(p)} className="text-left">
            {p.teks}
          </Tombol>
        </li>
      ))}
    </ul>
  );
}

type PropsPenulis = {
  sibuk: boolean;
  habis: boolean;
  onKirim: (teks: string) => void;
  onBerhenti: () => void;
};

function Penulis({ sibuk, habis, onKirim, onBerhenti }: PropsPenulis) {
  const id = useId();
  const [teks, setTeks] = useState('');
  const bisa = !sibuk && !habis && teks.trim() !== '';
  const kirim = () => {
    if (!bisa) return;
    onKirim(teks.trim());
    setTeks('');
  };
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        kirim();
      }}
      className="flex items-end gap-2"
    >
      <div className="min-w-0 flex-1">
        <label htmlFor={id} className="font-semibold">
          Pertanyaan
        </label>
        <textarea
          id={id}
          rows={2}
          value={teks}
          maxLength={500}
          disabled={habis}
          placeholder={habis ? 'Kuota bulan ini sudah habis' : 'Contoh: siapa yang menunggak lebih dari seminggu?'}
          onChange={(e) => setTeks(e.target.value)}
          onKeyDown={(e) => {
            // Shift+Enter untuk baris baru. Enter saat memilih saran kata tidak mengirim.
            if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return;
            e.preventDefault();
            kirim();
          }}
          className="mt-1 block w-full rounded-lg border border-redam/60 bg-kertas px-3 py-2"
        />
      </div>
      {sibuk ? (
        <Tombol onClick={onBerhenti}>Berhenti</Tombol>
      ) : (
        <Tombol ragam="utama" type="submit" disabled={!bisa}>
          Tanya
        </Tombol>
      )}
    </form>
  );
}

const pesanBaru = (isi: Partial<Pesan>): Pesan => ({
  id: crypto.randomUUID(),
  dariSaya: false,
  teks: '',
  kartu: [],
  ...isi,
});

/** Percakapan hanya ada di perangkat ini. Pindah halaman tidak menghapusnya, memuat ulang dan keluar menghapusnya. */
function usePercakapan(organisasi: string) {
  const klien = useQueryClient();
  const kunci = ['kos', organisasi, 'percakapan'];
  const { data: pesan } = useQuery<Pesan[]>({
    queryKey: kunci,
    queryFn: () => [],
    enabled: false,
    initialData: [],
    gcTime: 60 * 60_000,
  });
  const jalan = useRef<AbortController>(null);
  const [sibuk, setSibuk] = useState(false);
  const simpan = (ubah: (p: Pesan[]) => Pesan[]) => klien.setQueryData<Pesan[]>(kunci, (p) => ubah(p ?? []));
  // Jawaban yang ditinggalkan dihentikan, supaya tidak terus memakai kuota.
  useEffect(() => () => jalan.current?.abort(), []);

  const mulai = async (teks: string, kerja: (id: string, henti: AbortSignal) => Promise<void>) => {
    const henti = new AbortController();
    jalan.current = henti;
    const jawaban = pesanBaru({ proses: 'Membaca pertanyaan' });
    setSibuk(true);
    simpan((p) => [...p, pesanBaru({ dariSaya: true, teks }), jawaban]);
    await kerja(jawaban.id, henti.signal).catch((galat) =>
      ubahPesan(jawaban.id, (p) => ({
        ...p,
        proses: undefined,
        galat: henti.signal.aborted ? 'Jawaban dihentikan.' : pesanGalat(galat),
      })),
    );
    setSibuk(false);
  };
  const ubahPesan = (id: string, ubah: (p: Pesan) => Pesan) =>
    simpan((semua) => semua.map((p) => (p.id === id ? ubah(p) : p)));

  const { mutate: cepat } = useMutation({
    mutationFn: ({ kode, teks }: PertanyaanCepat) =>
      mulai(teks, async (id, signal) => {
        const { data } = await tanyaCepat({ ...api, signal, path: { organisasi, kode } });
        ubahPesan(id, (p) => ({ ...p, proses: undefined, teks: data.kalimat, kartu: [data] }));
      }),
  });
  const tanya = (pertanyaan: string) =>
    mulai(pertanyaan, async (id, signal) => {
      const isian = { pertanyaan, riwayat: riwayat(pesan) };
      await tanyakan(organisasi, isian, signal, (k) => ubahPesan(id, (p) => terapkan(p, k)));
    }).finally(() => klien.invalidateQueries({ queryKey: kunciAi(organisasi) }));

  return {
    pesan,
    sibuk,
    tanya,
    cepat,
    berhenti: () => jalan.current?.abort(),
    kosongkan: () => simpan(() => []),
  };
}
