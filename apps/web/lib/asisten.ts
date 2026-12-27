import type { IsianTanya, Kartu, Kiriman, Sorot } from './api';
import { TIDAK_TERHUBUNG } from './klien';

export type Pesan = {
  id: string;
  dariSaya: boolean;
  teks: string;
  kartu: Kartu[];
  sorot?: Sorot;
  /** Yang sedang dikerjakan. Kosong bila sudah selesai. */
  proses?: string;
  galat?: string;
  periksaAngka?: boolean;
  terpotong?: boolean;
};

const NAMA_ALAT: Record<string, string> = {
  daftar_tagihan: 'Membuka tagihan',
  rincian_tagihan: 'Membuka rincian tagihan',
  daftar_keluhan: 'Membuka laporan kerusakan',
  daftar_kontrak: 'Membuka kontrak',
  daftar_kamar: 'Membuka data kamar',
  laporan_uang: 'Membuka laporan uang',
  daftar_pengeluaran: 'Membuka pengeluaran',
  barang_perlu_diganti: 'Membuka riwayat servis',
  riwayat_barang: 'Membuka riwayat barang',
  daftar_pengumuman: 'Membuka pengumuman',
  sorot_3d: 'Menyiapkan sorotan 3D',
};

/** Terapkan satu kiriman server ke jawaban yang sedang ditulis. */
export function terapkan(p: Pesan, k: Kiriman): Pesan {
  switch (k.jenis) {
    case 'alat':
      return { ...p, proses: NAMA_ALAT[k.nama] ?? 'Membuka data' };
    case 'teks':
      return { ...p, teks: p.teks + k.teks, proses: 'Menulis jawaban' };
    case 'ulang':
      return { ...p, teks: '' };
    case 'kartu':
      return { ...p, kartu: [...p.kartu, k.kartu] };
    case 'sorot':
      return { ...p, sorot: k.sorot };
    case 'selesai':
      return { ...p, proses: undefined, periksaAngka: k.periksa_angka, terpotong: k.terpotong };
    case 'gagal':
      return { ...p, proses: undefined, galat: k.pesan };
  }
}

/** Percakapan yang dikirim kembali. Jawaban yang gagal dan kosong tidak ikut. */
export const riwayat = (pesan: Pesan[]): IsianTanya['riwayat'] =>
  pesan
    .filter((p) => p.teks && !p.galat)
    .slice(-8)
    .map((p) => ({ dari_saya: p.dariSaya, teks: p.teks }));

/** Pisahkan aliran SSE menjadi kiriman. Satu kiriman bisa terpotong di mana saja. */
export async function* bacaAliran(isi: ReadableStream<Uint8Array>): AsyncGenerator<Kiriman> {
  const pembaca = isi.getReader();
  const huruf = new TextDecoder();
  let sisa = '';
  try {
    for (;;) {
      const { done, value } = await pembaca.read();
      if (done) return;
      sisa += huruf.decode(value, { stream: true });
      const baris = sisa.split('\n');
      sisa = baris.pop() ?? '';
      for (const b of baris) if (b.startsWith('data: ')) yield JSON.parse(b.slice(6)) as Kiriman;
    }
  } finally {
    pembaca.cancel().catch(() => {});
  }
}

/** Kegagalan sebelum jawabannya mengalir dilempar sebagai `IsiGalat`. */
export async function tanyakan(
  organisasi: string,
  isian: IsianTanya,
  signal: AbortSignal,
  onKiriman: (k: Kiriman) => void,
) {
  const respons = await fetch(`/api/v1/organisasi/${organisasi}/ai/tanya`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(isian),
    signal,
  });
  if (!respons.ok) throw await respons.json().catch(() => null);
  let tuntas = false;
  if (respons.body) {
    for await (const k of bacaAliran(respons.body)) {
      tuntas ||= k.jenis === 'selesai' || k.jenis === 'gagal';
      onKiriman(k);
    }
  }
  if (!tuntas) onKiriman({ jenis: 'gagal', pesan: TIDAK_TERHUBUNG });
}
