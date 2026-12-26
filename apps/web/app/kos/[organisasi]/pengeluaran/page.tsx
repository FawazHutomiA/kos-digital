'use client';

import Link from 'next/link';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { Kosong, PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import {
  type BukuPengeluaran,
  batalkanPengeluaran,
  catatPengeluaran,
  type Kategori,
  type Pengeluaran,
} from '@/lib/api';
import { bacaRupiah, NAMA_BARANG, namaBulan, rupiah, tanggal } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { tambahBulan } from '@/lib/kontrak';
import { usePengeluaran, useProperti, useUbah } from '@/lib/kos';
import { useUnggahProperti } from '@/lib/unggah';
import { TautanNota } from '../keluhan/servis';
import { useKos } from '../kerangka';

const KATEGORI: Record<Kategori, string> = {
  servis: 'Servis',
  listrik: 'Listrik',
  air: 'Air',
  internet: 'Internet',
  kebersihan: 'Kebersihan',
  gaji: 'Gaji',
  pajak: 'Pajak dan izin',
  barang: 'Beli barang',
  lain: 'Lain-lain',
};

export default function PengeluaranHalaman() {
  const { id: organisasi } = useKos();
  const [bulan, setBulan] = useState<string>();
  const [catat, setCatat] = useState(false);
  const { data, error } = usePengeluaran(organisasi, bulan);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat pengeluaran" />;
  const geser = (n: number) => setBulan(tambahBulan(`${data.bulan}-01`, n).slice(0, 7));
  return (
    <div className="grid gap-6">
      {catat ? (
        <Catat buku={data} onTutup={() => setCatat(false)} />
      ) : (
        <Tombol ragam="utama" className="justify-self-start" onClick={() => setCatat(true)}>
          Catat pengeluaran
        </Tombol>
      )}
      <section aria-label="Pengeluaran sebulan" className="grid gap-4">
        <div>
          <h2 className="font-bold text-xl">{namaBulan(data.bulan)}</h2>
          <p>
            Jumlah <strong>{rupiah(data.jumlah)}</strong>
          </p>
        </div>
        <div className="flex flex-wrap gap-3">
          <Tombol onClick={() => geser(-1)}>Bulan sebelumnya</Tombol>
          <Tombol disabled={data.bulan >= data.hari_ini.slice(0, 7)} onClick={() => geser(1)}>
            Bulan berikutnya
          </Tombol>
        </div>
        {data.pengeluaran.length === 0 ? (
          <Kosong judul="Belum ada pengeluaran">
            Biaya servis barang masuk ke sini dengan sendirinya. Yang lain dicatat dari tombol di atas.
          </Kosong>
        ) : (
          <ul className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
            {data.pengeluaran.map((p) => (
              <Satu key={p.id} pengeluaran={p} />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

function Satu({ pengeluaran: p }: { pengeluaran: Pengeluaran }) {
  const { id: organisasi } = useKos();
  const [batal, setBatal] = useState(false);
  const ubah = useUbah(
    organisasi,
    (f) =>
      batalkanPengeluaran({
        ...api,
        path: { organisasi, pengeluaran: p.id },
        body: { alasan: isian(f, 'alasan').alasan },
      }),
    () => setBatal(false),
  );
  const dibatalkan = p.alasan_batal !== null;
  return (
    <li className="grid gap-2 py-4">
      <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-1">
        <div className="min-w-0">
          <p className="break-words font-semibold">{p.catatan}</p>
          <p className="text-redam">
            {KATEGORI[p.kategori]}
            {p.jenis && ` ${NAMA_BARANG[p.jenis]} kamar ${p.nomor}`} · {p.nama_properti}
          </p>
          <p className="break-words text-redam">
            {tanggal(p.tanggal)}, dicatat {p.dicatat_oleh}
          </p>
          {dibatalkan && <p className="break-words">Dibatalkan: {p.alasan_batal}</p>}
        </div>
        <p className={dibatalkan ? 'text-redam line-through' : 'font-bold'}>{rupiah(p.jumlah)}</p>
      </div>
      {batal && !dibatalkan ? (
        <Formulir
          judul={`Batalkan ${rupiah(p.jumlah)}`}
          teks="Batalkan pengeluaran"
          bahaya
          kirim={ubah}
          onTutup={() => setBatal(false)}
        >
          <Kolom
            label="Alasan"
            name="alasan"
            autoComplete="off"
            bantuan="Tidak bisa dikembalikan. Barisnya tetap terlihat, tetapi tidak dihitung."
            galat={galatKolom(ubah.error, 'alasan')}
          />
        </Formulir>
      ) : (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 empty:hidden">
          {p.keluhan && (
            <Link
              href={`/kos/${organisasi}/keluhan/${p.keluhan}`}
              className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
            >
              Buka keluhan
            </Link>
          )}
          <TautanNota pengeluaran={p} />
          {!dibatalkan && (
            <Tombol ragam="bahaya" onClick={() => setBatal(true)}>
              Batalkan
            </Tombol>
          )}
        </div>
      )}
    </li>
  );
}

function Catat({ buku, onTutup }: { buku: BukuPengeluaran; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const { data: properti, error } = useProperti(organisasi);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!properti) return <Memuat teks="Memuat properti" />;
  if (properti.length === 0) {
    return (
      <Kosong judul="Belum ada properti">Pengeluaran dicatat untuk satu properti. Tambahkan propertinya dulu.</Kosong>
    );
  }
  return <FormulirCatat buku={buku} properti={properti} onTutup={onTutup} />;
}

function FormulirCatat({
  buku,
  properti,
  onTutup,
}: {
  buku: BukuPengeluaran;
  properti: { id: string; nama: string }[];
  onTutup: () => void;
}) {
  const { id: organisasi } = useKos();
  const [kunci] = useState(() => crypto.randomUUID());
  const [tempat, setTempat] = useState(properti[0]?.id ?? '');
  const unggah = useUnggahProperti(organisasi, tempat);
  const ubah = useUbah(
    organisasi,
    async (f) => {
      const { kategori, jumlah, tanggal, catatan } = isian(f, 'kategori', 'jumlah', 'tanggal', 'catatan');
      const [berkas = null] = await unggah(f, 'berkas');
      const body = {
        kunci,
        properti: tempat,
        kategori: kategori as Kategori,
        jumlah: bacaRupiah(jumlah),
        tanggal,
        catatan,
        berkas,
      };
      return catatPengeluaran({ ...api, path: { organisasi }, body });
    },
    onTutup,
  );
  const galat = (kolom: string) => galatKolom(ubah.error, kolom);
  return (
    <Formulir judul="Catat pengeluaran" kirim={ubah} onTutup={onTutup}>
      <p className="mb-3 text-redam">Servis barang dicatat dari halaman kamar atau keluhannya, bukan di sini.</p>
      <div className="grid gap-x-4 sm:grid-cols-2">
        {properti.length > 1 && (
          <Pilihan label="Properti" value={tempat} onChange={(e) => setTempat(e.target.value)}>
            {properti.map((p) => (
              <option key={p.id} value={p.id}>
                {p.nama}
              </option>
            ))}
          </Pilihan>
        )}
        <Pilihan label="Jenis" name="kategori" galat={galat('kategori')}>
          {(Object.keys(KATEGORI) as Kategori[])
            .filter((k) => k !== 'servis')
            .map((k) => (
              <option key={k} value={k}>
                {KATEGORI[k]}
              </option>
            ))}
        </Pilihan>
        <Kolom label="Jumlah (rupiah)" name="jumlah" inputMode="numeric" autoComplete="off" galat={galat('jumlah')} />
        <Kolom
          type="date"
          label="Tanggal"
          name="tanggal"
          required
          max={buku.hari_ini}
          defaultValue={buku.hari_ini}
          galat={galat('tanggal')}
        />
        <Kolom
          label="Keterangan"
          name="catatan"
          autoComplete="off"
          maxLength={200}
          bantuan="Contoh: token listrik lantai 1"
          galat={galat('catatan')}
        />
        {buku.bisa_unggah && (
          <Kolom
            type="file"
            label="Foto nota (boleh kosong)"
            name="berkas"
            accept="image/*,application/pdf"
            className="[&_input]:py-2"
            galat={galat('berkas')}
          />
        )}
      </div>
    </Formulir>
  );
}
