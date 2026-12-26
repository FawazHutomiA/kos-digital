'use client';

import Link from 'next/link';
import type { RefObject } from 'react';
import { Memuat } from '@/komponen/halaman-kecil';
import { KePilihan } from '@/komponen/ke-pilihan';
import { Lencana } from '@/komponen/lencana';
import { PesanGalat } from '@/komponen/pesan';
import { kelasTombol } from '@/komponen/tombol';
import type { Jenis } from '@/lib/api';
import { meter, NAMA_BARANG, rupiah, tanggal } from '@/lib/bangunan';
import { bisaDibuka, type Denah, type KamarDenah, type Pilihan } from '@/lib/denah';
import { pesanGalat } from '@/lib/klien';
import { useKamar } from '@/lib/kos';
import type { Susunan } from '@/lib/tata';
import { useKos } from '../../../kerangka';
import { usePropertiIni } from '../kerangka-properti';
import { Simulasi } from './simulasi';

type Judul = RefObject<HTMLHeadingElement | null>;
type Pilih = (p: Pilihan) => void;

const TAUTAN =
  'flex min-h-11 items-center justify-between gap-3 px-4 py-2 font-semibold hover:bg-latar aria-[current=true]:bg-aksen-muda aria-[current=true]:text-aksen';

export function DaftarLantai({
  denah,
  lantai,
  judul,
  onPilih,
}: {
  denah: Denah;
  lantai?: number;
  judul: Judul;
  onPilih: Pilih;
}) {
  const p = usePropertiIni();
  const penghuni = useKos().peran === 'penghuni';
  const namaTipe = (id: string) => p.tipe.find((t) => t.id === p.kamar.find((k) => k.id === id)?.tipe)?.nama;
  return (
    <section aria-label="Daftar kamar" className="grid gap-4">
      <h3 ref={judul} tabIndex={-1} className="font-bold text-lg">
        {penghuni ? 'Kamar saya' : lantai ? `Lantai ${lantai}` : 'Semua kamar'}
      </h3>
      {penghuni && <p className="text-redam">Kamar lain digambar abu-abu dan tidak bisa dibuka.</p>}
      {denah.lantai
        .filter((l) => !lantai || l.nomor === lantai)
        .map((l) => ({ nomor: l.nomor, semua: l.kamar.length, kamar: l.kamar.filter(bisaDibuka) }))
        .filter((l) => !penghuni || l.kamar.length > 0)
        .map((l) => (
          <div key={l.nomor}>
            {!lantai && <h4 className="mb-1 font-semibold text-redam">Lantai {l.nomor}</h4>}
            {l.kamar.length === 0 ? (
              <p className="text-redam">Belum ada kamar di lantai ini.</p>
            ) : (
              <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
                {l.kamar.map((k) => (
                  <li key={k.id}>
                    <KePilihan pilihan={{ kamar: k.id }} onPilih={onPilih} className={TAUTAN}>
                      <span className="min-w-0">
                        <span className="block break-all">{k.nomor}</span>
                        <span className="block font-normal text-redam">{namaTipe(k.id)}</span>
                      </span>
                      {k.warna !== 'lain' && <Lencana ragam={k.warna} />}
                    </KePilihan>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ))}
    </section>
  );
}

export function PanelKamar({
  kamar: k,
  pilihan,
  susunan,
  judul,
  onPilih,
  onSusunan,
}: {
  kamar: KamarDenah;
  pilihan: Pilihan;
  susunan: Susunan;
  judul: Judul;
  onPilih: Pilih;
  onSusunan: (s: Susunan) => void;
}) {
  const { id: organisasi, peran } = useKos();
  const p = usePropertiIni();
  const data = p.kamar.find((x) => x.id === k.id);
  const tipe = p.tipe.find((t) => t.id === data?.tipe);
  if (!data || !tipe) return null;
  return (
    <section aria-label={`Kamar ${k.nomor}`} className="grid gap-5">
      <div>
        <KePilihan
          pilihan={{ lantai: k.lantai }}
          onPilih={onPilih}
          className="inline-flex min-h-11 items-center font-semibold text-aksen underline"
        >
          Kembali ke lantai {k.lantai}
        </KePilihan>
        <h3 ref={judul} tabIndex={-1} className="break-all font-bold text-xl">
          Kamar {k.nomor}
        </h3>
        <p>
          {tipe.nama} · {meter(tipe.lebar_cm)} × {meter(tipe.panjang_cm)} m
        </p>
        {data.harga !== null && <p>{rupiah(data.harga)} per bulan</p>}
        {data.hunian && (
          <p className="mt-2 flex flex-wrap items-center gap-2">
            <Lencana ragam={data.hunian} />
            {data.pembayaran && <Lencana ragam={data.pembayaran} />}
            {data.kontrak && (
              <Link
                href={`/kos/${organisasi}/penghuni/${data.kontrak}`}
                className="inline-flex min-h-11 items-center break-words font-semibold text-aksen underline"
              >
                {peran === 'penghuni' ? 'Kontrak saya' : data.penghuni}
              </Link>
            )}
          </p>
        )}
        {peran !== 'penghuni' && (
          <Link href={`/kos/${organisasi}/properti/${p.id}/kamar/${k.id}`} className={`${kelasTombol()} mt-2`}>
            Buka rincian kamar
          </Link>
        )}
      </div>
      <div>
        <h4 className="mb-2 font-bold">Barang</h4>
        {k.barang.length === 0 ? (
          <p className="text-redam">Tipe kamar ini tidak punya barang.</p>
        ) : (
          <ul className="divide-y divide-garis overflow-hidden rounded-xl border border-garis bg-kertas">
            {k.barang.map((j) => (
              <li key={j}>
                <KePilihan
                  pilihan={{ kamar: k.id, barang: j }}
                  onPilih={onPilih}
                  aria-current={pilihan.barang === j ? 'true' : undefined}
                  className={TAUTAN}
                >
                  {NAMA_BARANG[j]}
                </KePilihan>
                {pilihan.barang === j && <RiwayatBarang kamar={k.id} jenis={j} />}
              </li>
            ))}
          </ul>
        )}
        {k.tidakMuat.length > 0 && (
          <p className="mt-2 text-[13px] text-redam">
            Tidak digambar karena tidak muat di ukuran kamar ini:{' '}
            {k.tidakMuat.map((j) => NAMA_BARANG[j].toLowerCase()).join(', ')}.
          </p>
        )}
      </div>
      {data.harga !== null && data.hunian === 'kosong' && (
        <Simulasi kamar={k} harga={data.harga} susunan={susunan} onSusunan={onSusunan} />
      )}
    </section>
  );
}

function RiwayatBarang({ kamar, jenis }: { kamar: string; jenis: Jenis }) {
  const { id: organisasi } = useKos();
  const { data, error } = useKamar(organisasi, kamar);
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat riwayat" />;
  const riwayat = data.barang.filter((b) => b.jenis === jenis);
  return (
    <ul aria-label={`Riwayat ${NAMA_BARANG[jenis]}`} className="grid gap-1 px-4 pt-2 pb-3">
      {riwayat.map((b) => (
        <li key={b.id} className={b.dilepas ? 'text-redam' : ''}>
          {b.dipasang ? `Dipasang ${tanggal(b.dipasang)}` : 'Tanggal pasang belum diisi'}
          {b.dilepas && `, dilepas ${tanggal(b.dilepas)}`}
        </li>
      ))}
    </ul>
  );
}
