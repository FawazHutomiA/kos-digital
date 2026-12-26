import type { Jenis } from './api';

/** Bentuk yang digambar. Meja lebar hanya ada di simulasi. */
export type Bentuk = Jenis | 'meja_lebar';

export type Letak = {
  jenis: Jenis;
  bentuk: Bentuk;
  /** Meter, dari tengah lantai kamar. Pintu ada di z negatif, sisi kiri. */
  pos: [number, number, number];
  rot: number;
};

export type Susunan = 'tipe' | 'kerja' | 'dua';

/** Modal dan tambahan sewa hanya titik awal simulasi. Pengguna bisa mengubahnya. */
export const SUSUNAN: Record<Susunan, { nama: string; modal: number; tambahSewa: number }> = {
  tipe: { nama: 'Sesuai tipe kamar', modal: 0, tambahSewa: 0 },
  kerja: { nama: 'Meja kerja lebar', modal: 900_000, tambahSewa: 100_000 },
  dua: { nama: 'Dua kasur, tanpa meja', modal: 1_800_000, tambahSewa: 350_000 },
};

export function isiSusunan(barang: Jenis[], susunan: Susunan): Bentuk[] {
  if (susunan === 'kerja') return [...barang.filter((j) => j !== 'meja'), 'meja_lebar'];
  if (susunan === 'dua') return [...barang.filter((j) => j !== 'kasur' && j !== 'meja'), 'kasur', 'kasur'];
  return barang;
}

const jenisDari = (b: Bentuk): Jenis => (b === 'meja_lebar' ? 'meja' : b);

/** Panjang tiap barang di sepanjang dinding. */
const PANJANG = { kamar_mandi: 1.35, lemari: 1, meja: 1.1, meja_lebar: 1.7, kasur: 2.06 } as const;
type BarangLantai = keyof typeof PANJANG;
const URUT: BarangLantai[] = ['kamar_mandi', 'lemari', 'meja', 'meja_lebar', 'kasur'];

/** Ruang ayun pintu di pojok kiri belakang. */
const PINTU = 0.85;
const SELA = 0.02;
type Sisi = 'kiri' | 'kanan';

/** Tata barang di sepanjang dinding kiri dan kanan. Yang tidak muat dilaporkan, tidak dipaksakan. */
export function tata(lebar: number, panjang: number, isi: Bentuk[]): { letak: Letak[]; tidakMuat: Jenis[] } {
  const kolom: Record<Sisi, BarangLantai[]> = { kiri: [], kanan: [] };
  const sisa = { kiri: panjang - PINTU - 0.03, kanan: panjang - 0.05 };
  const tidakMuat: Jenis[] = [];
  const taruh = (b: BarangLantai, pilihan: Sisi[]) => {
    const sisi = pilihan.find((s) => sisa[s] + 1e-9 >= PANJANG[b]);
    if (!sisi) {
      tidakMuat.push(jenisDari(b));
      return;
    }
    kolom[sisi].push(b);
    sisa[sisi] -= PANJANG[b] + SELA;
  };

  if (isi.includes('kamar_mandi')) taruh('kamar_mandi', ['kanan']);
  const kasur = isi.filter((b) => b === 'kasur').length;
  if (kasur > 0) taruh('kasur', ['kanan', 'kiri']);
  // Kasur kedua harus berseberangan, dan masih ada jalan di antaranya.
  if (kasur > 1) taruh('kasur', lebar >= 2.65 && !kolom.kiri.includes('kasur') ? ['kiri'] : []);
  for (const b of ['lemari', 'meja', 'meja_lebar'] as const) if (isi.includes(b)) taruh(b, ['kiri', 'kanan']);

  const letak: Letak[] = [];
  for (const sisi of ['kiri', 'kanan'] as const) {
    const arah = sisi === 'kiri' ? -1 : 1;
    let z = -panjang / 2 + (sisi === 'kiri' ? PINTU : 0.05);
    for (const b of kolom[sisi].sort((a, c) => URUT.indexOf(a) - URUT.indexOf(c))) {
      const p = PANJANG[b];
      if (b === 'kamar_mandi') {
        letak.push({ jenis: b, bentuk: b, pos: [lebar / 2 - 0.05, 0, -panjang / 2 + 0.05], rot: 0 });
      } else {
        const x = arah * (lebar / 2 - (b === 'kasur' ? 0.57 : 0.35));
        const rot = sisi === 'kanan' && b !== 'kasur' ? Math.PI : 0;
        letak.push({ jenis: jenisDari(b), bentuk: b, pos: [x, 0, z + p / 2], rot });
      }
      z += p + SELA;
    }
  }
  const dinding = (jenis: Jenis, x: number, y: number, z: number) =>
    letak.push({ jenis, bentuk: jenis, pos: [-lebar / 2 + x, y, z], rot: 0 });
  if (isi.includes('lampu')) dinding('lampu', 1.38, 2.1, -panjang / 2 + 0.05);
  if (isi.includes('ac')) dinding('ac', 0.19, 2.35, panjang / 2 - 1.05);
  if (isi.includes('kipas')) dinding('kipas', 0.15, 2.25, panjang / 2 - (isi.includes('ac') ? 0.3 : 1.05));
  return { letak, tidakMuat };
}

/** Kotak yang ditempati barang dilihat dari atas, relatif ke `pos` sebelum diputar: [x0, x1, z0, z1]. */
const ALAS: Record<Bentuk, [number, number, number, number]> = {
  kamar_mandi: [-1.23, 0, 0, 1.33],
  lemari: [-0.28, 0.32, -0.5, 0.5],
  meja: [-0.28, 0.73, -0.55, 0.55],
  meja_lebar: [-0.28, 0.73, -0.85, 0.85],
  kasur: [-0.5, 0.5, -1.03, 1.03],
  ac: [-0.12, 0.13, -0.45, 0.45],
  kipas: [-0.1, 0.19, -0.27, 0.27],
  lampu: [-0.12, 0.12, 0, 0.27],
};

export type Kotak = { x0: number; x1: number; z0: number; z1: number };

export function alas({ bentuk, pos, rot }: Letak): Kotak {
  const [x0, x1, z0, z1] = ALAS[bentuk];
  // Barang hanya pernah diputar setengah lingkaran.
  return rot === 0
    ? { x0: pos[0] + x0, x1: pos[0] + x1, z0: pos[2] + z0, z1: pos[2] + z1 }
    : { x0: pos[0] - x1, x1: pos[0] - x0, z0: pos[2] - z1, z1: pos[2] - z0 };
}

/** Perkiraan setahun. Hanya untuk ditampilkan, tidak pernah disimpan. */
export function simulasiSewa(harga: number, bulanTerisi: number, modal: number) {
  const tahunan = harga * bulanTerisi;
  return { tahunan, bersih: tahunan - modal };
}
