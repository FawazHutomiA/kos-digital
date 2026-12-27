'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { aturAi, type KeadaanAi } from '@/lib/api';
import { waktuSingkat } from '@/lib/format';
import { api, pesanGalat } from '@/lib/klien';
import { kunciAi } from '@/lib/kos';
import { useKos } from '../kerangka';

function useAtur() {
  const { id: organisasi } = useKos();
  const klien = useQueryClient();
  return useMutation({
    mutationFn: (aktif: boolean) => aturAi({ ...api, path: { organisasi }, body: { aktif, setuju: aktif } }),
    onSuccess: () => klien.invalidateQueries({ queryKey: kunciAi(organisasi) }),
  });
}

/** Bila isi ketentuan ini berubah, naikkan nomor ketentuannya di API supaya owner menyetujuinya lagi. */
export function Persetujuan({ gratis }: { gratis: boolean }) {
  const [setuju, setSetuju] = useState(false);
  const atur = useAtur();
  return (
    <section aria-label="Nyalakan asisten AI" className="grid gap-3 rounded-xl border border-garis bg-kertas px-5 py-4">
      <h3 className="font-bold text-lg">Nyalakan asisten AI</h3>
      <p>
        Setelah dinyalakan, Anda, penjaga, dan penghuni bisa menulis pertanyaan sendiri. Masing-masing hanya mendapat
        jawaban dari data yang memang boleh ia buka.
      </p>
      <div>
        <h4 className="font-semibold">Yang dikirim ke Google Gemini untuk menjawab</h4>
        <ul className="ml-5 list-disc">
          <li>Pertanyaan dan percakapan yang sedang terbuka</li>
          <li>
            Data yang ditanyakan: nama properti, nomor kamar, tagihan, kontrak, laporan kerusakan, pengumuman, dan
            laporan uang
          </li>
        </ul>
      </div>
      <div>
        <h4 className="font-semibold">Yang tidak dikirim</h4>
        <ul className="ml-5 list-disc">
          <li>Foto, bukti transfer, email, dan kata sandi</li>
          <li>Nama dan nomor HP penghuni. Namanya diganti, misalnya “penghuni kamar 102”</li>
        </ul>
      </div>
      <p>
        Penyamaran ini tidak sempurna. Nama yang diketik sendiri dan tidak dikenali sistem bisa ikut terkirim. Google
        memproses data ini di luar Indonesia dan dapat menyimpannya sementara. Tom Kos hanya mencatat jumlah pemakaian,
        bukan isi percakapannya.
      </p>
      {gratis && (
        <div className="rounded-lg border border-garis px-4 py-3">
          <h4 className="font-semibold">Masa uji: memakai versi gratis</h4>
          <p>
            Google memakai semua yang dikirim untuk mengembangkan produknya, dan petugasnya bisa membacanya. Nyalakan
            hanya untuk mencoba dengan data contoh, jangan untuk kos yang berisi data penghuni asli.
          </p>
        </div>
      )}
      <p>Beri tahu penjaga dan penghuni sebelum menyalakannya. Anda bisa mematikannya kapan saja.</p>
      <label className="flex min-h-11 items-center gap-3 font-semibold">
        <input
          type="checkbox"
          checked={setuju}
          onChange={(e) => setSetuju(e.target.checked)}
          className="size-5 flex-none"
        />
        {gratis
          ? 'Saya setuju data di atas dikirim ke Google Gemini versi gratis'
          : 'Saya setuju data di atas dikirim ke Google Gemini'}
      </label>
      {atur.error && <PesanGalat>{pesanGalat(atur.error)}</PesanGalat>}
      <Tombol
        ragam="utama"
        disabled={!setuju}
        sibuk={atur.isPending}
        onClick={() => atur.mutate(true)}
        className="justify-self-start"
      >
        Nyalakan asisten AI
      </Tombol>
    </section>
  );
}

export function MatikanAi({ ai }: { ai: KeadaanAi }) {
  const atur = useAtur();
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-garis border-t pt-4">
      <p className="min-w-0 flex-1 basis-60 text-[13px] text-redam">
        {ai.disetujui_pada &&
          `Pengiriman data ke Google Gemini disetujui ${ai.disetujui_oleh}, ${waktuSingkat(ai.disetujui_pada)}.`}
      </p>
      {atur.error && <PesanGalat>{pesanGalat(atur.error)}</PesanGalat>}
      <Tombol sibuk={atur.isPending} onClick={() => atur.mutate(false)}>
        Matikan asisten AI
      </Tombol>
    </div>
  );
}
