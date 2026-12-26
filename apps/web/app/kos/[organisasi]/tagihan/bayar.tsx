'use client';

import { useRef, useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { type BukuKontrak, type CaraBayar, catatPembayaran, unggahBukti } from '@/lib/api';
import { bacaRupiah, isianHarga } from '@/lib/bangunan';
import { kecilkan } from '@/lib/foto';
import { isian } from '@/lib/isian';
import { api, galatKolom } from '@/lib/klien';
import { useUbah } from '@/lib/kos';
import { useKos } from '../kerangka';

/** Yang wajar dibayar sekarang: semua yang sudah atau segera jatuh tempo, atau tagihan berikutnya. */
function usulanJumlah({ tagihan }: BukuKontrak): number {
  const belum = tagihan.filter((t) => (t.sisa ?? 0) > 0).toReversed();
  const mendesak = belum.filter((t) => t.status !== 'mendatang');
  return (mendesak.length > 0 ? mendesak : belum.slice(0, 1)).reduce((n, t) => n + (t.sisa ?? 0), 0);
}

export const TEKS_BAYAR = {
  owner: 'Catat pembayaran',
  penjaga: 'Catat setoran tunai',
  penghuni: 'Kirim bukti transfer',
};

export function Bayar({ kontrak, buku, onTutup }: { kontrak: string; buku: BukuKontrak; onTutup: () => void }) {
  const { id: organisasi, peran } = useKos();
  const path = { organisasi, kontrak };
  // Satu kunci untuk satu formulir. Tombol yang tertekan dua kali, atau dicoba lagi
  // setelah koneksi putus, tetap tercatat sebagai satu pembayaran.
  const [kunci] = useState(() => crypto.randomUUID());
  const [metode, setMetode] = useState<CaraBayar>(peran === 'penghuni' ? 'transfer' : 'tunai');
  const terunggah = useRef<{ berkas: File; id: string } | null>(null);
  const ubah = useUbah(
    organisasi,
    async (f) => {
      const { jumlah, tanggal } = isian(f, 'jumlah', 'tanggal');
      const berkas = new FormData(f).get('berkas');
      let bukti: string | null = null;
      if (berkas instanceof File && berkas.size > 0) {
        if (terunggah.current?.berkas !== berkas) {
          const { data } = await unggahBukti({ ...api, path, body: await kecilkan(berkas) });
          terunggah.current = { berkas, id: data.id };
        }
        bukti = terunggah.current.id;
      }
      const body = { kunci, jumlah: bacaRupiah(jumlah), tanggal, metode, berkas: bukti };
      return catatPembayaran({ ...api, path, body });
    },
    onTutup,
  );
  const galat = (kolom: string) => galatKolom(ubah.error, kolom);
  const usulan = usulanJumlah(buku);
  return (
    <Formulir judul={TEKS_BAYAR[peran]} teks={peran === 'owner' ? 'Simpan' : 'Kirim'} kirim={ubah} onTutup={onTutup}>
      {peran !== 'owner' && (
        <p className="mb-3 text-redam">Tagihan dianggap lunas setelah owner mengesahkan pembayaran ini.</p>
      )}
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          label="Jumlah (rupiah)"
          name="jumlah"
          inputMode="numeric"
          autoComplete="off"
          defaultValue={usulan > 0 ? isianHarga(usulan) : ''}
          bantuan="Boleh kurang atau lebih dari tagihannya."
          galat={galat('jumlah')}
        />
        <Kolom
          type="date"
          label={peran === 'penghuni' ? 'Tanggal transfer' : 'Tanggal uang diterima'}
          name="tanggal"
          required
          max={buku.hari_ini}
          defaultValue={buku.hari_ini}
          galat={galat('tanggal')}
        />
        {peran === 'owner' && (
          <Pilihan
            label="Cara bayar"
            value={metode}
            onChange={(e) => setMetode(e.target.value as CaraBayar)}
            galat={galat('metode')}
          >
            <option value="tunai">Tunai</option>
            <option value="transfer">Transfer</option>
          </Pilihan>
        )}
        {metode === 'transfer' && buku.bisa_unggah && (
          <Kolom
            type="file"
            label={peran === 'penghuni' ? 'Bukti transfer' : 'Bukti transfer (boleh kosong)'}
            name="berkas"
            accept="image/*,application/pdf"
            className="[&_input]:py-2"
            bantuan="Foto, tangkapan layar, atau PDF."
            galat={galat('berkas')}
          />
        )}
      </div>
    </Formulir>
  );
}
