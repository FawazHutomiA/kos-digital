'use client';

import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { Bagikan } from '@/komponen/bagikan';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { bacaPenghuni, IsianDataPenghuni } from '@/komponen/isian-penghuni';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { PilihPeriode } from '@/komponen/pilih-periode';
import { Tombol } from '@/komponen/tombol';
import {
  aturJaminan,
  aturPenghuni,
  batalkanKontrak,
  perpanjangKontrak,
  pindahKamar,
  type RincianKontrak,
  rencanaKeluar,
  setujuiKontrak,
  undangPenghuni,
} from '@/lib/api';
import { bacaRupiah, isianHarga, tanggal } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { menempati, tambahBulan, tambahHari } from '@/lib/kontrak';
import { useBangunan, useUbah } from '@/lib/kos';
import { useKos } from '../../kerangka';
import { Keluar } from './keluar';

type Props = { kontrak: RincianKontrak; onTutup: () => void };

const FORMULIR = {
  setujui: { teks: 'Setujui', Isi: Setujui },
  perpanjang: { teks: 'Perpanjang', Isi: Perpanjang },
  pindah: { teks: 'Pindah kamar', Isi: Pindah },
  rencana: { teks: 'Rencana keluar', Isi: Rencana },
  keluar: { teks: 'Proses keluar', Isi: Keluar },
  jaminan: { teks: 'Ubah jaminan', Isi: Jaminan },
  data: { teks: 'Ubah data', Isi: UbahData },
  batal: { teks: 'Batalkan', Isi: Batal },
};
type Nama = keyof typeof FORMULIR;

function pilihan(k: RincianKontrak, owner: boolean): Nama[] {
  if (!owner) return k.tahap === 'usulan' && k.buatan_saya ? ['batal'] : [];
  if (k.tahap === 'usulan') return ['setujui', 'data', 'batal'];
  if (k.tahap === 'akan_masuk') return ['pindah', 'perpanjang', 'jaminan', 'data', 'batal'];
  if (menempati(k.tahap)) return ['perpanjang', 'pindah', 'rencana', 'keluar', 'jaminan', 'data'];
  return ['data'];
}

/** Yang bisa dilakukan pada kontrak ini. Satu formulir terbuka pada satu waktu. */
export function Tindakan({ kontrak: k }: { kontrak: RincianKontrak }) {
  const { id: organisasi, peran } = useKos();
  const [buka, setBuka] = useState<Nama | null>(null);
  const undang = useMutation({
    mutationFn: async () => (await undangPenghuni({ ...api, path: { organisasi, penghuni: k.penghuni } })).data,
  });
  const semua = pilihan(k, peran === 'owner');
  const bisaDiundang = menempati(k.tahap) && !k.data_penghuni.punya_akun;
  // Tahapnya bisa berubah karena orang lain, sehingga formulir yang terbuka tidak berlaku lagi.
  const Isi = buka && semua.includes(buka) ? FORMULIR[buka].Isi : null;
  if (undang.data) {
    return (
      <Bagikan
        judul={`Undangan untuk ${k.nama}`}
        tautan={`${window.location.origin}/undangan#${undang.data.token}`}
        onTutup={undang.reset}
      >
        Berikan hanya kepada {k.nama}. Setelah bergabung, ia bisa melihat kontrak dan kamarnya sendiri. Tautan ini
        berlaku 3 hari dan hanya bisa dipakai satu kali.
      </Bagikan>
    );
  }
  if (Isi) return <Isi kontrak={k} onTutup={() => setBuka(null)} />;
  if (semua.length === 0 && !bisaDiundang) return null;
  return (
    <section aria-label="Tindakan" className="grid gap-3">
      {undang.error && <PesanGalat>{pesanGalat(undang.error)}</PesanGalat>}
      <div className="flex flex-wrap gap-3">
        {semua.map((n, i) => (
          <Tombol key={n} ragam={n === 'batal' ? 'bahaya' : i === 0 ? 'utama' : 'biasa'} onClick={() => setBuka(n)}>
            {n === 'batal' && k.tahap === 'usulan' ? (peran === 'owner' ? 'Tolak' : 'Tarik usulan') : FORMULIR[n].teks}
          </Tombol>
        ))}
        {bisaDiundang && (
          <Tombol sibuk={undang.isPending} onClick={() => undang.mutate()}>
            Undang ke aplikasi
          </Tombol>
        )}
      </div>
    </section>
  );
}

const useJalur = (k: RincianKontrak) => ({ organisasi: useKos().id, kontrak: k.id });

function KolomRupiah({ kolom, label, awal, galat }: { kolom: string; label: string; awal: number; galat: unknown }) {
  return (
    <Kolom
      label={`${label} (rupiah)`}
      name={kolom}
      inputMode="numeric"
      autoComplete="off"
      defaultValue={isianHarga(awal)}
      galat={galatKolom(galat, kolom)}
    />
  );
}

function Setujui({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const ubah = useUbah(
    path.organisasi,
    (f) => {
      const { harga, jaminan } = isian(f, 'harga', 'jaminan');
      return setujuiKontrak({ ...api, path, body: { harga: bacaRupiah(harga), jaminan: bacaRupiah(jaminan) } });
    },
    onTutup,
  );
  return (
    <Formulir judul={`Setujui ${k.nama} di kamar ${k.nomor}`} teks="Setujui" kirim={ubah} onTutup={onTutup}>
      <div className="grid gap-x-4 sm:grid-cols-2">
        <KolomRupiah kolom="harga" label="Harga per bulan" awal={k.harga ?? 0} galat={ubah.error} />
        <KolomRupiah kolom="jaminan" label="Uang jaminan" awal={k.jaminan ?? 0} galat={ubah.error} />
      </div>
    </Formulir>
  );
}

function Perpanjang({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const kini = k.ketentuan.find((t) => t.sekarang) ?? k.ketentuan[0];
  const periode = kini?.periode_bulan ?? 1;
  // Masa baru menyambung masa lama. Bila tidak ada batasnya, mulai hari ini.
  const sambung = k.sampai && k.sampai >= k.hari_ini ? tambahHari(k.sampai, 1) : k.hari_ini;
  const berlaku = kini && sambung < kini.berlaku ? kini.berlaku : sambung;
  const ubah = useUbah(
    path.organisasi,
    (f) => {
      const d = isian(f, 'sampai', 'berlaku', 'harga', 'periode');
      const body = {
        sampai: d.sampai || null,
        berlaku: d.berlaku,
        harga: bacaRupiah(d.harga),
        periode_bulan: Number(d.periode),
      };
      return perpanjangKontrak({ ...api, path, body });
    },
    onTutup,
  );
  const galat = (kolom: string) => galatKolom(ubah.error, kolom);
  return (
    <Formulir judul="Perpanjang kontrak" teks="Perpanjang" kirim={ubah} onTutup={onTutup}>
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Kolom
          type="date"
          label="Sampai"
          name="sampai"
          defaultValue={tambahHari(tambahBulan(berlaku, periode), -1)}
          bantuan="Kosongkan bila tanpa batas waktu."
          galat={galat('sampai')}
        />
        <Kolom
          type="date"
          label="Harga baru berlaku mulai"
          name="berlaku"
          required
          defaultValue={berlaku}
          bantuan="Sebelum tanggal ini, harga lama tetap dipakai."
          galat={galat('berlaku')}
        />
        <KolomRupiah kolom="harga" label="Harga per bulan" awal={k.harga ?? 0} galat={ubah.error} />
        <PilihPeriode awal={periode} galat={galat('periode_bulan')} />
      </div>
      {k.rencana_keluar && <p className="mb-4 text-redam">Rencana keluar yang sudah dicatat akan dihapus.</p>}
    </Formulir>
  );
}

function Pindah({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const { data, error } = useBangunan(path.organisasi, k.properti);
  const [pilih, setPilih] = useState('');
  const ubah = useUbah(
    path.organisasi,
    (f) => {
      const d = isian(f, 'kamar', 'tanggal', 'harga');
      return pindahKamar({ ...api, path, body: { kamar: d.kamar, tanggal: d.tanggal, harga: bacaRupiah(d.harga) } });
    },
    onTutup,
  );
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat kamar kosong" />;
  const kosong = data.kamar.filter((x) => x.hunian === 'kosong');
  const kamar = kosong.find((x) => x.id === pilih) ?? kosong[0];
  if (!kamar) {
    return (
      <div className="grid justify-items-start gap-3">
        <Kosong judul="Tidak ada kamar kosong">Semua kamar lain di properti ini sudah terisi atau dipesan.</Kosong>
        <Tombol onClick={onTutup}>Tutup</Tombol>
      </div>
    );
  }
  return (
    <Formulir judul="Pindah kamar" teks="Pindahkan" kirim={ubah} onTutup={onTutup}>
      <p className="mb-3 text-redam">Kontrak dan uang jaminannya tetap. Kamar lamanya langsung kosong.</p>
      <div className="grid gap-x-4 sm:grid-cols-2">
        <Pilihan
          label="Kamar baru"
          name="kamar"
          value={kamar.id}
          onChange={(e) => setPilih(e.target.value)}
          galat={galatKolom(ubah.error, 'kamar')}
        >
          {kosong.map((x) => (
            <option key={x.id} value={x.id}>
              {x.nomor}, lantai {x.lantai}
            </option>
          ))}
        </Pilihan>
        <Kolom
          type="date"
          label="Tanggal pindah"
          name="tanggal"
          required
          defaultValue={k.tahap === 'akan_masuk' ? k.mulai : k.hari_ini}
          galat={galatKolom(ubah.error, 'tanggal')}
        />
        {/* Diberi key, supaya harganya mengikuti kamar yang dipilih. */}
        <KolomRupiah
          key={kamar.id}
          kolom="harga"
          label="Harga per bulan di kamar baru"
          awal={kamar.harga ?? 0}
          galat={ubah.error}
        />
      </div>
    </Formulir>
  );
}

function Rencana({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const ubah = useUbah(
    path.organisasi,
    (f) => rencanaKeluar({ ...api, path, body: { tanggal: isian(f, 'tanggal').tanggal || null } }),
    onTutup,
  );
  return (
    <Formulir judul="Rencana keluar" kirim={ubah} onTutup={onTutup}>
      <div className="max-w-xs">
        <Kolom
          type="date"
          label="Tanggal keluar"
          name="tanggal"
          defaultValue={k.rencana_keluar ?? k.sampai ?? ''}
          bantuan="Kosongkan bila tidak jadi keluar."
          galat={galatKolom(ubah.error, 'tanggal')}
        />
      </div>
      <p className="mb-4 text-redam">Kamarnya ditandai akan kosong. Kontrak berjalan sampai proses keluar selesai.</p>
    </Formulir>
  );
}

function Jaminan({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const ubah = useUbah(
    path.organisasi,
    (f) => aturJaminan({ ...api, path, body: { jaminan: bacaRupiah(isian(f, 'jaminan').jaminan) } }),
    onTutup,
  );
  return (
    <Formulir judul="Ubah uang jaminan" kirim={ubah} onTutup={onTutup}>
      <div className="max-w-xs">
        <KolomRupiah kolom="jaminan" label="Uang jaminan yang diterima" awal={k.jaminan ?? 0} galat={ubah.error} />
      </div>
    </Formulir>
  );
}

function UbahData({ kontrak: k, onTutup }: Props) {
  const { organisasi } = useJalur(k);
  const ubah = useUbah(
    organisasi,
    (f) => aturPenghuni({ ...api, path: { organisasi, penghuni: k.penghuni }, body: bacaPenghuni(f) }),
    onTutup,
  );
  return (
    <Formulir judul="Ubah data penghuni" kirim={ubah} onTutup={onTutup}>
      <IsianDataPenghuni awal={k.data_penghuni} galat={ubah.error} />
    </Formulir>
  );
}

function Batal({ kontrak: k, onTutup }: Props) {
  const path = useJalur(k);
  const ubah = useUbah(
    path.organisasi,
    (f) => batalkanKontrak({ ...api, path, body: { alasan: isian(f, 'alasan').alasan } }),
    onTutup,
  );
  const usulan = k.tahap === 'usulan';
  return (
    <Formulir
      judul={usulan ? 'Batalkan usulan' : `Batalkan kontrak mulai ${tanggal(k.mulai)}`}
      teks={usulan ? 'Batalkan usulan' : 'Batalkan kontrak'}
      bahaya
      kirim={ubah}
      onTutup={onTutup}
    >
      <Kolom
        label="Alasan"
        name="alasan"
        autoComplete="off"
        bantuan="Tidak bisa dikembalikan. Alasannya tetap tersimpan."
        galat={galatKolom(ubah.error, 'alasan')}
      />
    </Formulir>
  );
}
