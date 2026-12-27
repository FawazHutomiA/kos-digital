'use client';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Formulir } from '@/komponen/formulir';
import { Memuat } from '@/komponen/halaman-kecil';
import { KartuPaket } from '@/komponen/kartu-paket';
import { Kolom, Pilihan } from '@/komponen/kolom';
import { Konfirmasi } from '@/komponen/konfirmasi';
import { PesanGalat } from '@/komponen/pesan';
import { KepalaBaris, Sel, Tabel } from '@/komponen/tabel';
import { kelasTombol, Tombol } from '@/komponen/tombol';
import {
  batalkanLangganan,
  bayarLangganan,
  bukaLangganan,
  type KeadaanPaket,
  type Paket,
  type PilihanPaket,
  pilihPaket,
  type TagihanLangganan,
} from '@/lib/api';
import { rupiah, tanggal } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { api, galatKolom, pesanGalat } from '@/lib/klien';
import { useSegarkan, useUbah } from '@/lib/kos';
import { PAKET } from '@/lib/paket';
import { KUNCI_SAYA } from '@/lib/saya';
import { useKos } from '../kerangka';
import { Bantuan } from './bantuan';
import { Penutupan } from './penutupan';

export default function LanggananHalaman() {
  const { id: organisasi } = useKos();
  const [pilihan, setPilihan] = useState<Paket>();
  const { data, error } = useQuery({
    queryKey: ['kos', organisasi, 'langganan'],
    queryFn: async ({ signal }) => (await bukaLangganan({ ...api, signal, path: { organisasi } })).data,
  });
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat langganan" />;
  const terbuka = data.tagihan.find((t) => t.status === 'menunggu' || t.status === 'diperiksa');
  const dipilih = data.pilihan.find((p) => p.paket === pilihan);
  const lunas = data.tagihan.filter((t) => t.status === 'lunas');
  return (
    <div className="grid gap-8">
      <Keadaan data={data} />
      {terbuka && <Tagihan tagihan={terbuka} caraBayar={data.cara_bayar} />}
      <section aria-label="Pilih paket" className="grid gap-4">
        <h2 className="font-bold text-xl">Pilih paket</h2>
        {!data.cara_bayar && (
          <p>Paket berbayar belum dibuka. Sampai dibuka, masa berlaku kos Anda diperpanjang sendiri.</p>
        )}
        {dipilih && dipilih.paket !== 'gratis' ? (
          <Beli key={dipilih.paket} pilihan={dipilih} kamar={data.kamar} onTutup={() => setPilihan(undefined)} />
        ) : (
          <ul className="grid gap-4 md:grid-cols-3">
            {data.pilihan.map((p) => (
              <KartuPaket
                key={p.paket}
                paket={p.paket}
                tanda={p.paket === data.paket && data.keadaan !== 'coba' ? 'Paket Anda' : undefined}
              >
                <Pilih data={data} pilihan={p} diperiksa={terbuka?.status === 'diperiksa'} onPilih={setPilihan} />
              </KartuPaket>
            ))}
          </ul>
        )}
      </section>
      {lunas.length > 0 && <Pembayaran tagihan={lunas} />}
      <section aria-label="Data Anda" className="grid justify-items-start gap-3">
        <h2 className="font-bold text-xl">Data Anda</h2>
        <p className="max-w-2xl">
          Unduh semua data kos ini sebagai file CSV di dalam satu ZIP. Bisa dilakukan kapan saja di semua paket, juga
          setelah berhenti berlangganan. Foto dan bukti transfer tidak ikut. Isinya memuat data penghuni, jadi simpan
          baik-baik.
        </p>
        <a href={`/api/v1/organisasi/${organisasi}/ekspor`} download className={kelasTombol()}>
          Unduh semua data
        </a>
      </section>
      <Bantuan />
      <Penutupan />
    </div>
  );
}

function Keadaan({ data: d }: { data: KeadaanPaket }) {
  const baris = [
    ['Paket', d.keadaan === 'coba' ? `${PAKET[d.paket].nama}, masa coba` : PAKET[d.paket].nama],
    ['Berlaku sampai', d.sampai ? tanggal(d.sampai) : 'Tanpa batas waktu'],
    ['Kamar', String(d.kamar)],
    ['Penjaga', String(d.penjaga)],
    ['Pertanyaan asisten bulan ini', `${d.ai_terpakai} dari ${d.ai_kuota}`],
  ];
  return (
    <section aria-label="Paket sekarang" className="grid gap-4">
      <h2 className="font-bold text-xl">Langganan</h2>
      {d.keadaan === 'tenggang' && d.terkunci_setelah && (
        <PesanGalat>
          Masa berlaku sudah habis. Kos Anda masih berjalan sampai {tanggal(d.terkunci_setelah)}, setelah itu datanya
          hanya bisa dibaca.
        </PesanGalat>
      )}
      <dl className="grid gap-x-8 rounded-xl border border-garis bg-kertas px-5 py-2 sm:grid-cols-3">
        {baris.map(([nama, nilai]) => (
          <div key={nama} className="py-3">
            <dt className="text-redam">{nama}</dt>
            <dd className="font-bold text-lg">{nilai}</dd>
          </div>
        ))}
      </dl>
      {d.keadaan === 'coba' && (
        <p className="text-redam">
          Selama masa coba semua isi paket Pro terbuka. Setelah habis, kos dengan paling banyak 5 kamar tanpa penjaga
          pindah ke paket Gratis dengan sendirinya.
        </p>
      )}
    </section>
  );
}

function Pilih({
  data,
  pilihan: p,
  diperiksa,
  onPilih,
}: {
  data: KeadaanPaket;
  pilihan: PilihanPaket;
  diperiksa: boolean;
  onPilih: (p: Paket) => void;
}) {
  const { id: organisasi } = useKos();
  const klien = useQueryClient();
  const segarkan = useSegarkan(organisasi);
  const gratis = useMutation({
    mutationFn: () => pilihPaket({ ...api, path: { organisasi }, body: { paket: 'gratis', bulan: 1 } }),
    // Kos yang terkunci terbuka lagi, dan itu dibaca dari akunnya.
    onSuccess: () => Promise.all([segarkan(), klien.invalidateQueries({ queryKey: KUNCI_SAYA })]),
  });
  if (p.halangan) return <p className="text-redam">{p.halangan}</p>;
  if (p.paket === 'gratis') {
    if (data.paket === 'gratis') return null;
    return (
      <div className="grid gap-3">
        {gratis.error && <PesanGalat>{pesanGalat(gratis.error)}</PesanGalat>}
        <Tombol sibuk={gratis.isPending} aria-label="Pilih paket Gratis" onClick={() => gratis.mutate()}>
          Pilih
        </Tombol>
      </div>
    );
  }
  if (!data.cara_bayar) return null;
  return (
    <div className="grid gap-3">
      <p>
        Untuk {data.kamar} kamar: <strong>{rupiah(p.sebulan)}</strong> sebulan
      </p>
      <Tombol
        ragam="utama"
        disabled={diperiksa}
        aria-label={`Pilih paket ${PAKET[p.paket].nama}`}
        onClick={() => onPilih(p.paket)}
      >
        {p.paket === data.paket && data.keadaan !== 'coba' ? 'Perpanjang' : 'Pilih'}
      </Tombol>
    </div>
  );
}

function Beli({ pilihan: p, kamar, onTutup }: { pilihan: PilihanPaket; kamar: number; onTutup: () => void }) {
  const { id: organisasi } = useKos();
  const [bulan, setBulan] = useState(1);
  const kirim = useUbah(
    organisasi,
    () => pilihPaket({ ...api, path: { organisasi }, body: { paket: p.paket, bulan } }),
    onTutup,
  );
  return (
    <Formulir judul={`Paket ${PAKET[p.paket].nama}`} kirim={kirim} teks="Buat tagihan" onTutup={onTutup}>
      <Pilihan
        label="Untuk berapa bulan"
        name="bulan"
        value={bulan}
        onChange={(e) => setBulan(Number(e.target.value))}
        galat={galatKolom(kirim.error, 'bulan')}
        className="max-w-xs"
      >
        {[1, 3, 6, 12].map((b) => (
          <option key={b} value={b}>
            {b} bulan
          </option>
        ))}
      </Pilihan>
      <p className="mb-4">
        {kamar} kamar, {bulan} bulan: <strong>{rupiah(p.sebulan * bulan)}</strong>
        <span className="block text-redam">
          Bila naik dari paket yang masih berjalan, sisanya langsung menjadi potongan di tagihan.
        </span>
      </p>
    </Formulir>
  );
}

function Tagihan({ tagihan: t, caraBayar }: { tagihan: TagihanLangganan; caraBayar: string }) {
  const { id: organisasi } = useKos();
  const segarkan = useSegarkan(organisasi);
  const path = { organisasi, faktur: t.id };
  const bayar = useUbah(
    organisasi,
    (f) => bayarLangganan({ ...api, path, body: isian(f, 'pengirim') }),
    () => {},
  );
  const batal = useMutation({ mutationFn: () => batalkanLangganan({ ...api, path }), onSuccess: segarkan });
  return (
    <section aria-label="Tagihan langganan" className="grid gap-4">
      <h2 className="font-bold text-xl">Tagihan {t.nomor}</h2>
      <div className="rounded-xl border border-garis bg-kertas p-5">
        <p>
          Paket {PAKET[t.paket].nama}, {t.bulan} bulan, {t.kamar} kamar
        </p>
        {t.potongan > 0 && (
          <p className="text-redam">
            {rupiah(t.harga)} dikurangi sisa paket lama {rupiah(t.potongan)}
          </p>
        )}
        <p className="mt-2 font-extrabold text-2xl">{rupiah(t.jumlah)}</p>
        {t.status === 'menunggu' && (
          <p className="mt-3 whitespace-pre-line break-words">
            {caraBayar}
            {'\n'}
            Tulis {t.nomor} di berita transfer.
          </p>
        )}
      </div>
      {t.status === 'diperiksa' ? (
        <p>
          Pembayaran atas nama {t.pengirim} sedang diperiksa. Paketnya aktif begitu uangnya kami terima, dan kabarnya
          masuk ke kotak masuk.
        </p>
      ) : (
        <>
          {t.catatan && <PesanGalat>Pembayaran belum ditemukan. {t.catatan}</PesanGalat>}
          <Formulir judul="Sudah mentransfer?" kirim={bayar} teks="Saya sudah transfer">
            <Kolom
              label="Nama pemilik rekening"
              name="pengirim"
              bantuan="Supaya transfernya mudah kami temukan."
              galat={galatKolom(bayar.error, 'pengirim')}
              className="max-w-sm"
            />
          </Formulir>
          {batal.error && <PesanGalat>{pesanGalat(batal.error)}</PesanGalat>}
          <div>
            <Konfirmasi
              tombol="Batalkan tagihan"
              judul="Batalkan tagihan ini?"
              sibuk={batal.isPending}
              onSetuju={() => batal.mutate()}
            >
              Jangan dibatalkan bila Anda sudah mentransfer.
            </Konfirmasi>
          </div>
        </>
      )}
    </section>
  );
}

function Pembayaran({ tagihan }: { tagihan: TagihanLangganan[] }) {
  return (
    <section aria-label="Pembayaran langganan" className="grid gap-3">
      <h2 className="font-bold text-xl">Pembayaran langganan</h2>
      <Tabel judul="Pembayaran langganan" kolom={['Nomor', 'Paket', 'Masa berlaku', 'Dibayar']} angka={[3]}>
        {tagihan.map((t) => (
          <tr key={t.id}>
            <KepalaBaris>{t.nomor}</KepalaBaris>
            <Sel>{PAKET[t.paket].nama}</Sel>
            <Sel>{t.dari && t.sampai && `${tanggal(t.dari)} sampai ${tanggal(t.sampai)}`}</Sel>
            <Sel angka>{rupiah(t.jumlah)}</Sel>
          </tr>
        ))}
      </Tabel>
    </section>
  );
}
