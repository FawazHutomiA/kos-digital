import * as THREE from 'three';
import type { Denah, KamarDenah, LantaiDenah } from '@/lib/denah';
import { WARNA_HUNIAN } from '@/lib/hunian';
import { type Bagian, gabung, geser, kotak, tabung } from './bentuk';

/** Tinggi ruang, tebal pelat, dan jarak antarlantai dalam meter. */
export const RUANG = 2.8;
export const PELAT = 0.22;
export const TINGKAT = RUANG + PELAT;
const LORONG = 1.4;
const DINDING = '#f2f0ea';
const BESI = '#59636f';

/** Pelat, pagar lorong, tangga, dan tiang satu lantai. Tetap terlihat saat satu kamar dibuka. */
export function rangka(l: LantaiDenah, d: Denah): THREE.BufferGeometry {
  const f = l.nomor - 1;
  const [x0, z0] = [-d.lebar / 2, -d.panjang / 2];
  const pagar = z0 - LORONG + 0.05;
  const isi: Bagian[] = [
    [kotak(d.lebar + 0.24, PELAT, d.panjang + LORONG + 0.1), '#d3d7da', [0, -PELAT / 2, -LORONG / 2]],
  ];
  if (f > 0) {
    isi.push([kotak(1.3, PELAT, LORONG), '#d3d7da', [x0 - 0.6, -PELAT / 2, z0 - LORONG / 2]]);
    isi.push([kotak(d.lebar + 1.4, 0.06, 0.06), BESI, [-0.6, 1, pagar]]);
    const n = Math.round((d.lebar + 1.2) / 0.75);
    for (let i = 0; i <= n; i++) {
      isi.push([kotak(0.03, 1, 0.03), BESI, [x0 - 1.2 + (i * (d.lebar + 1.2)) / n, 0.5, pagar]]);
    }
  }
  if (l.nomor < d.lantai.length) {
    const anak = 15;
    for (let i = 0; i < anak; i++) {
      const y = ((i + 1) * TINGKAT) / anak;
      const tebal = f > 0 ? 0.12 : y;
      const warna = i % 2 ? '#dcdedd' : '#d2d5d5';
      isi.push([kotak(1, tebal, 0.29), warna, [x0 - 0.65, y - PELAT - tebal / 2, z0 + 3.7 - i * 0.29]]);
    }
  }
  // Tiang di bagian tanpa kamar, supaya lantai di atasnya tidak tampak melayang.
  if (l.lebar < d.lebar - 0.1) {
    const sisi = l.kamar.length === 0 ? [-1, 1] : [1];
    for (const s of sisi) {
      for (const z of [-z0 - 0.1, z0]) {
        isi.push([kotak(0.2, RUANG, 0.2), DINDING, [s * (d.lebar / 2 - 0.1), RUANG / 2, z]]);
      }
    }
  }
  return gabung(isi);
}

const sekat = (panjang: number): Bagian[] => [[kotak(0.1, RUANG, panjang), DINDING, [0, RUANG / 2, 0]]];

function dindingPintu(lebar: number): Bagian[] {
  const x = -lebar / 2;
  return [
    [kotak(0.2, RUANG, 0.1), DINDING, [x + 0.1, RUANG / 2, 0]],
    [kotak(lebar - 1, RUANG, 0.1), DINDING, [x + 1 + (lebar - 1) / 2, RUANG / 2, 0]],
    [kotak(0.8, 0.7, 0.1), DINDING, [x + 0.6, RUANG - 0.35, 0]],
    [kotak(0.78, 2.1, 0.05), '#3f6b63', [x + 0.6, 1.05, 0]],
    [tabung(0.03, 0.03, 0.08, 10), '#d8b45a', [x + 0.9, 1, 0.05], [Math.PI / 2, 0, 0]],
  ];
}

function alasKamar(k: KamarDenah, d: Denah): Bagian[] {
  // Kamar yang lebih pendek dari lantainya: garis tepinya menempel di lantai, bukan di pinggir pelat.
  const diPinggir = k.panjang > d.panjang - 0.01;
  const { tepi, alas } = WARNA_HUNIAN[k.hunian ?? 'lain'];
  return [
    [kotak(k.lebar - 0.1, 0.02, k.panjang), alas, [0, 0.01, 0]],
    [
      kotak(k.lebar - 0.06, diPinggir ? PELAT + 0.03 : 0.06, 0.09),
      tepi,
      [0, diPinggir ? -PELAT / 2 + 0.01 : 0.03, k.panjang / 2 + 0.07],
    ],
  ];
}

/** Dinding dan alas semua kamar di satu lantai, menjadi satu geometri. */
export function dindingLantai(l: LantaiDenah, d: Denah): THREE.BufferGeometry | null {
  if (l.kamar.length === 0) return null;
  const z0 = -d.panjang / 2;
  const isi: Bagian[] = [];
  l.kamar.forEach((k, i) => {
    isi.push(...geser([...alasKamar(k, d), ...geser(dindingPintu(k.lebar), 0, 0, -k.panjang / 2)], k.x, 0, k.z));
    const p = Math.max(k.panjang, l.kamar[i - 1]?.panjang ?? 0);
    isi.push(...geser(sekat(p), k.x - k.lebar / 2, 0, z0 + p / 2));
    if (i === l.kamar.length - 1) isi.push(...geser(sekat(k.panjang), k.x + k.lebar / 2, 0, z0 + k.panjang / 2));
  });
  return gabung(isi);
}

/** Bagian satu kamar secara terpisah, supaya dinding di depan kamera bisa disembunyikan. */
export const bagianKamar = (k: KamarDenah, d: Denah) => ({
  alas: gabung(alasKamar(k, d)),
  sekat: gabung(sekat(k.panjang)),
  belakang: gabung(dindingPintu(k.lebar)),
});

function motor(warna: string): Bagian[] {
  return [
    ...[-0.6, 0.6].map(
      (z): Bagian => [new THREE.TorusGeometry(0.26, 0.08, 8, 22), '#20262e', [0, 0.3, z], [0, Math.PI / 2, 0]],
    ),
    [kotak(0.22, 0.3, 0.8), warna, [0, 0.55, -0.15]],
    [kotak(0.26, 0.12, 0.7), '#20262e', [0, 0.77, -0.2]],
    [kotak(0.3, 0.55, 0.1), warna, [0, 0.62, 0.42], [-0.3, 0, 0]],
    [kotak(0.62, 0.05, 0.05), BESI, [0, 0.98, 0.42]],
  ];
}

export function halaman({ lebar, panjang }: Denah): THREE.BufferGeometry {
  const [x0, z0] = [-lebar / 2, -panjang / 2];
  return gabung([
    [kotak(lebar + 9.4, 0.4, panjang + 9), '#c9cfd3', [0.4, -0.42, 0.4]],
    [kotak(lebar + 8.8, 0.05, 3), '#b4bbc1', [0.4, -0.2, panjang / 2 + 3.1]],
    [kotak(1.7, 0.08, 4), '#8fae7c', [x0 - 3.1, -0.19, z0 - 0.8]],
    [tabung(0.12, 0.16, 1.9, 10), '#7a5b3d', [x0 - 3, 0.7, z0 - 1.4]],
    [new THREE.IcosahedronGeometry(1.1, 1), '#5f9360', [x0 - 3, 2.3, z0 - 1.4]],
    [new THREE.IcosahedronGeometry(0.75, 1), '#6fa36c', [x0 - 2.6, 3.1, z0 - 1]],
    ...['#c43d34', '#2f5fae', '#2d3440'].flatMap((warna, i) =>
      geser(motor(warna), lebar / 2 + 1.5 + i * 0.95, -0.18, panjang / 2 - 0.6),
    ),
  ]);
}

export function atap({ lebar, panjang }: Denah): THREE.BufferGeometry {
  const [x0, z0] = [-lebar / 2, -panjang / 2];
  const toren = Math.max(0, lebar / 2 - 2.3);
  const isi: Bagian[] = [
    [kotak(lebar + 0.7, PELAT, panjang + LORONG + 0.7), '#c2c8cd', [0, -PELAT / 2, -LORONG / 2]],
    ...[panjang / 2 + 0.3, z0 - LORONG - 0.3].map(
      (z): Bagian => [kotak(lebar + 0.7, 0.32, 0.1), '#e6e4dd', [0, 0.16, z]],
    ),
    ...[-1, 1].map(
      (s): Bagian => [kotak(0.1, 0.32, panjang + LORONG + 0.7), '#e6e4dd', [s * (lebar / 2 + 0.3), 0.16, -LORONG / 2]],
    ),
    ...[-0.5, 0.5].flatMap((a) =>
      [-0.5, 0.5].map((b): Bagian => [kotak(0.09, 0.8, 0.09), BESI, [toren + a, 0.4, -1 + b]]),
    ),
    [kotak(1.3, 0.08, 1.3), BESI, [toren, 0.82, -1]],
    [tabung(0.66, 0.66, 1.25, 28), '#e8742a', [toren, 1.48, -1]],
    [tabung(0.25, 0.66, 0.26, 28), '#e8742a', [toren, 2.23, -1]],
    [tabung(0.26, 0.26, 0.09), '#b9551a', [toren, 2.4, -1]],
  ];
  if (lebar >= 8) {
    const x = x0 + 1.9;
    const jemuran: [string, number, number][] = [
      ['#4f6fa8', 0.6, 0.7],
      ['#f4f5f6', 1.4, 0.6],
      ['#d9a441', 2.2, 0.55],
    ];
    isi.push(
      [kotak(0.06, 1.5, 0.06), BESI, [x, 0.75, -1]],
      [kotak(0.06, 1.5, 0.06), BESI, [x + 3, 0.75, -1]],
      [kotak(3, 0.02, 0.02), BESI, [x + 1.5, 1.42, -1]],
      ...jemuran.map(([warna, a, w]): Bagian => [kotak(w, 0.8, 0.02), warna, [x + a, 1.02, -1]]),
    );
  }
  return gabung(isi);
}
