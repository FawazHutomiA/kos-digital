import { expect, test } from 'vitest';
import type { Jenis } from './api';
import { SEMUA_BARANG } from './bangunan';
import { alamatPilihan, bacaPilihan, susunDenah } from './denah';
import type { Mode } from './hunian';
import { alas, type Bentuk, isiSusunan, type Kotak, SUSUNAN, type Susunan, simulasiSewa, tata } from './tata';

const DI_DINDING: Bentuk[] = ['ac', 'kipas', 'lampu'];
const semuaPilihan = Array.from({ length: 2 ** SEMUA_BARANG.length }, (_, n) =>
  SEMUA_BARANG.filter((_, i) => n & (1 << i)),
);

/** Setiap ukuran yang diizinkan API per 10 cm, setiap gabungan barang, dan setiap susunan simulasi. */
test('perabot tidak keluar kamar dan tidak bertabrakan', () => {
  const salah: string[] = [];
  let diperiksa = 0;
  for (let cm = 240; cm <= 600; cm += 10) {
    for (let p = 240; p <= 700; p += 10) {
      const [lebar, panjang] = [cm / 100, p / 100];
      for (const barang of semuaPilihan) {
        for (const s of Object.keys(SUSUNAN) as Susunan[]) {
          const { letak } = tata(lebar, panjang, isiSusunan(barang, s));
          const kotak = letak.map((l) => ({ ...alas(l), dinding: DI_DINDING.includes(l.bentuk) }));
          const nama = () => `${lebar}x${panjang} ${s} ${barang}`;
          diperiksa++;
          kotak.forEach((a, i) => {
            const e = 1e-6;
            if (a.x0 < -lebar / 2 - e || a.x1 > lebar / 2 + e || a.z0 < -panjang / 2 - e || a.z1 > panjang / 2 + e) {
              salah.push(`keluar ${nama()}`);
            }
            for (const b of kotak.slice(i + 1)) {
              if (a.dinding === b.dinding && bertumpuk(a, b)) salah.push(`bertabrakan ${nama()}`);
            }
          });
        }
      }
    }
  }
  expect(salah.slice(0, 5)).toEqual([]);
  expect(diperiksa).toBeGreaterThan(600_000);
});

const bertumpuk = (a: Kotak, b: Kotak) =>
  a.x1 > b.x0 + 1e-6 && b.x1 > a.x0 + 1e-6 && a.z1 > b.z0 + 1e-6 && b.z1 > a.z0 + 1e-6;

test('barang yang tidak muat dilaporkan', () => {
  const lengkap: Jenis[] = ['ac', 'kasur', 'lemari', 'meja', 'kamar_mandi', 'lampu'];
  expect(tata(3, 4, lengkap).tidakMuat).toEqual([]);
  expect(tata(3, 4, isiSusunan(lengkap, 'dua')).tidakMuat).toEqual([]);
  expect(tata(3, 3, lengkap).tidakMuat).toEqual(['meja']);
  expect(tata(3, 3, ['kasur', 'lemari', 'meja']).tidakMuat).toEqual([]);
  expect(tata(2.6, 5, ['kasur', 'kasur']).tidakMuat).toEqual(['kasur']);
});

const tipe = { id: 't', nama: 'Standar', lebar_cm: 300, panjang_cm: 400, harga: 1, barang: ['kasur'] as Jenis[] };
const kamar = (id: string, lantai: number, diarsipkan = false) => ({
  id,
  tipe: 't',
  nomor: id,
  lantai,
  harga: 1,
  diarsipkan,
  hunian: 'kosong' as const,
  kontrak: null,
  penghuni: null,
  pembayaran: null,
  keluhan: 0,
});
const properti = {
  nama: 'Melati',
  jumlah_lantai: 3,
  tipe: [tipe],
  kamar: [kamar('101', 1), kamar('102', 1), kamar('103', 1, true), kamar('201', 2)],
};

test('bangunan mengikuti data kamar, termasuk lantai yang masih kosong', () => {
  const d = susunDenah(properti);
  expect(d.lantai.map((l) => l.kamar.map((k) => k.nomor))).toEqual([['101', '102'], ['201'], []]);
  expect(d.lebar).toBe(6);
  expect(d.lantai[0]?.kamar.map((k) => k.x)).toEqual([-1.5, 1.5]);
  expect(susunDenah({ ...properti, tipe: [], kamar: [] }).lantai).toHaveLength(3);
});

test('warna kamar mengikuti pembayaran, keluhan, atau hunian', () => {
  const p = {
    ...properti,
    kamar: [
      { ...kamar('1', 1), hunian: 'terisi' as const, pembayaran: 'menunggak' as const },
      { ...kamar('2', 1), keluhan: 2 },
      { ...kamar('3', 1), hunian: null },
    ],
  };
  const warna = (mode: Mode) => susunDenah(p, mode).lantai[0]?.kamar.map((k) => k.warna);
  expect(warna('pembayaran')).toEqual(['menunggak', 'kosong', 'lain']);
  expect(warna('hunian')).toEqual(['terisi', 'kosong', 'lain']);
  expect(warna('keluhan')).toEqual(['beres', 'rusak', 'lain']);
});

test('pilihan bolak-balik lewat alamat', () => {
  const d = susunDenah(properti);
  for (const p of [
    {},
    { lantai: 2 },
    { kamar: '102', barang: undefined },
    { kamar: '102', barang: 'kasur' as const },
  ]) {
    expect(bacaPilihan(new URLSearchParams(alamatPilihan(p)), d)).toEqual(p);
  }
  const samar = susunDenah({ ...properti, kamar: [{ ...kamar('9', 1), hunian: null }] });
  expect(samar.lantai[0]?.kamar).toHaveLength(1);
  expect(bacaPilihan(new URLSearchParams('?kamar=9'), samar)).toEqual({});
  for (const salah of ['?kamar=103', '?kamar=x', '?lantai=9', '?lantai=dua']) {
    expect(bacaPilihan(new URLSearchParams(salah), d)).toEqual({});
  }
  expect(bacaPilihan(new URLSearchParams('?kamar=101&barang=ac'), d).barang).toBeUndefined();
});

test('simulasi sewa', () => {
  expect(simulasiSewa(1_500_000, 10, 900_000)).toEqual({ tahunan: 15_000_000, bersih: 14_100_000 });
  expect(simulasiSewa(0, 12, 900_000).bersih).toBe(-900_000);
});
