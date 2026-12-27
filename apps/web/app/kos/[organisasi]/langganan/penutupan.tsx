'use client';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { KolomSandi } from '@/komponen/kolom-sandi';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { batalTutupKos, tutupKos } from '@/lib/api';
import { tanggal } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { KUNCI_SAYA } from '@/lib/saya';
import { useKos } from '../kerangka';

/** Menutup usaha kos. Datanya baru dihapus tiga puluh hari kemudian. */
export function Penutupan() {
  const { id: organisasi, bantuan, hapus_pada } = useKos();
  const klien = useQueryClient();
  const [buka, setBuka] = useState(false);
  const segarkan = () => klien.invalidateQueries({ queryKey: KUNCI_SAYA });
  const tutup = useMutation({
    mutationFn: (f: HTMLFormElement) => tutupKos({ ...api, path: { organisasi }, body: isian(f, 'kata_sandi') }),
    onSuccess: async () => {
      await segarkan();
      setBuka(false);
    },
  });
  const batal = useMutation({
    mutationFn: () => batalTutupKos({ ...api, path: { organisasi } }),
    onSuccess: segarkan,
  });
  if (bantuan) return null;
  return (
    <section aria-label="Tutup kos" className="grid justify-items-start gap-3">
      <h2 className="font-bold text-xl">Tutup kos</h2>
      {hapus_pada ? (
        <>
          <p className="max-w-2xl">
            Semua data kos ini dihapus pada {tanggal(hapus_pada)}. Sampai hari itu semuanya masih bisa dibuka dan
            diunduh.
          </p>
          {batal.error && <PesanGalat>{pesanGalat(batal.error)}</PesanGalat>}
          <Tombol ragam="utama" sibuk={batal.isPending} onClick={() => batal.mutate()}>
            Batalkan penutupan
          </Tombol>
        </>
      ) : buka ? (
        <Formulir
          judul="Tutup kos ini?"
          kirim={tutup}
          teks="Jadwalkan penghapusan"
          bahaya
          onTutup={() => setBuka(false)}
        >
          <p className="mb-4">
            Bangunan, penghuni, tagihan, keluhan, foto, dan riwayatnya dihapus untuk selamanya setelah 30 hari. Selama
            itu Anda masih bisa membatalkannya. Unduh dulu datanya bila masih diperlukan.
          </p>
          <KolomSandi
            label="Kata sandi Anda"
            name="kata_sandi"
            autoComplete="current-password"
            galat={galatKolom(tutup.error, 'kata_sandi')}
            className="max-w-sm"
          />
        </Formulir>
      ) : (
        <>
          <p className="max-w-2xl">
            Berhenti memakai Tom Kos dan menghapus semua data kos ini. Penghapusannya baru terjadi 30 hari kemudian.
          </p>
          <Tombol ragam="bahaya" onClick={() => setBuka(true)}>
            Tutup kos
          </Tombol>
        </>
      )}
    </section>
  );
}
