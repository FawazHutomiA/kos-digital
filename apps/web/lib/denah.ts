import type { Bangunan, Hunian, Jenis } from './api';
import { type Mode, type NamaWarna, warnaKamar } from './hunian';
import { type Letak, tata } from './tata';

export type KamarDenah = {
  id: string;
  nomor: string;
  lantai: number;
  /** Tengah kamar dari tengah bangunan, dalam meter. */
  x: number;
  z: number;
  lebar: number;
  panjang: number;
  /** Kosong untuk kamar milik orang lain, yang nomornya juga tidak dikirim ke penghuni. */
  hunian: Hunian | null;
  warna: NamaWarna;
  /** Jumlah keluhan yang belum selesai. */
  keluhan: number;
  barang: Jenis[];
  letak: Letak[];
  /** Barang yang ada di tipenya, tetapi tidak punya tempat di ukuran ini. */
  tidakMuat: Jenis[];
};

/** Kamar orang lain digambar tanpa isi dan tidak bisa dibuka. */
export const bisaDibuka = (k: KamarDenah) => k.hunian !== null;

export type LantaiDenah = { nomor: number; lebar: number; kamar: KamarDenah[] };

export type Denah = { nama: string; lebar: number; panjang: number; lantai: LantaiDenah[] };

/** Bila ada `sorot`, hanya kamar itu yang berwarna. Kamar berjajar dari kiri, sesuai urutan nomornya. Kamar di arsip tidak digambar. */
export function susunDenah(
  p: Pick<Bangunan, 'nama' | 'jumlah_lantai' | 'tipe' | 'kamar'>,
  mode: Mode = 'hunian',
  sorot: string[] = [],
): Denah {
  const isi = p.kamar.flatMap((k) => {
    const tipe = p.tipe.find((t) => t.id === k.tipe);
    return tipe && !k.diarsipkan ? [{ k, tipe, lebar: tipe.lebar_cm / 100, panjang: tipe.panjang_cm / 100 }] : [];
  });
  const perLantai = Array.from({ length: p.jumlah_lantai }, (_, i) => isi.filter((d) => d.k.lantai === i + 1));
  const lebarLantai = perLantai.map((l) => l.reduce((n, d) => n + d.lebar, 0));
  const lebar = Math.max(3, ...lebarLantai);
  const panjang = Math.max(3, ...isi.map((d) => d.panjang));
  // Kamar bertipe sama memakai hasil penataan yang sama.
  const tataan = new Map(p.tipe.map((t) => [t.id, tata(t.lebar_cm / 100, t.panjang_cm / 100, t.barang)]));
  return {
    nama: p.nama,
    lebar,
    panjang,
    lantai: perLantai.map((l, i) => {
      let x = -lebar / 2;
      const kamar = l.map((d) => {
        const tengah = x + d.lebar / 2;
        x += d.lebar;
        return {
          id: d.k.id,
          nomor: d.k.nomor,
          lantai: i + 1,
          x: tengah,
          z: -panjang / 2 + d.panjang / 2,
          lebar: d.lebar,
          panjang: d.panjang,
          hunian: d.k.hunian,
          warna: sorot.length > 0 && !sorot.includes(d.k.id) ? 'lain' : warnaKamar(d.k, mode),
          keluhan: d.k.keluhan,
          barang: d.tipe.barang,
          ...(tataan.get(d.tipe.id) ?? { letak: [], tidakMuat: [] }),
        };
      });
      return { nomor: i + 1, lebar: lebarLantai[i] ?? 0, kamar };
    }),
  };
}

/** Yang sedang dibuka di bangunan. Kosong semua berarti seluruh bangunan. */
export type Pilihan = { lantai?: number; kamar?: string; barang?: Jenis };

/** Pilihan menjadi alamat, supaya bisa dibagikan dan tombol kembali berfungsi. */
export function alamatPilihan({ lantai, kamar, barang }: Pilihan): string {
  if (kamar) return `?kamar=${kamar}${barang ? `&barang=${barang}` : ''}`;
  return lantai ? `?lantai=${lantai}` : '?';
}

/** Kamar yang disorot asisten. ID yang tidak ada di bangunan ini diabaikan. */
export const bacaSorot = (cari: Pick<URLSearchParams, 'get'>, kamar: { id: string }[]): string[] => {
  const diminta = cari.get('sorot')?.split(',') ?? [];
  return kamar.map((k) => k.id).filter((id) => diminta.includes(id));
};

/** Alamat yang tidak cocok dengan bangunannya diabaikan, bukan dianggap kesalahan. */
export function bacaPilihan(cari: Pick<URLSearchParams, 'get'>, denah: Denah): Pilihan {
  const kamar = denah.lantai.flatMap((l) => l.kamar).find((k) => bisaDibuka(k) && k.id === cari.get('kamar'));
  if (kamar) return { kamar: kamar.id, barang: kamar.barang.find((j) => j === cari.get('barang')) };
  const lantai = denah.lantai.find((l) => String(l.nomor) === cari.get('lantai'));
  return lantai ? { lantai: lantai.nomor } : {};
}
