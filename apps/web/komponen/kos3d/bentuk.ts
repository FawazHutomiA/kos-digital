import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import type { Bentuk } from '@/lib/tata';

type Tiga = [number, number, number];
/** Satu bentuk dasar: geometri, warna, posisi, dan putaran. */
export type Bagian = [THREE.BufferGeometry, string, Tiga?, Tiga?];

/** Semua benda memakai bahan yang sama. Warnanya tersimpan di geometri, jadi perintah gambarnya sedikit. */
export const BAHAN = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85 });
export const BAHAN_PILIH = new THREE.MeshStandardMaterial({
  vertexColors: true,
  roughness: 0.85,
  emissive: 0x3d5bd9,
  emissiveIntensity: 0.38,
});

export const kotak = (x: number, y: number, z: number) => new THREE.BoxGeometry(x, y, z);
export const tabung = (atas: number, bawah: number, tinggi: number, sisi = 20) =>
  new THREE.CylinderGeometry(atas, bawah, tinggi, sisi);

const matriks = new THREE.Matrix4();
const putar = new THREE.Quaternion();
const satu = new THREE.Vector3(1, 1, 1);

/** Gabungkan banyak bentuk menjadi satu geometri. Bentuk asalnya dibuang. */
export function gabung(bagian: Bagian[]): THREE.BufferGeometry {
  const semua = bagian.map(([asal, warna, pos = [0, 0, 0], rot = [0, 0, 0]]) => {
    const g = asal.index ? asal.toNonIndexed() : asal.clone();
    asal.dispose();
    g.deleteAttribute('uv');
    g.applyMatrix4(matriks.compose(new THREE.Vector3(...pos), putar.setFromEuler(new THREE.Euler(...rot)), satu));
    const c = new THREE.Color(warna);
    const jumlah = g.getAttribute('position').count;
    const isi = new Float32Array(jumlah * 3);
    for (let i = 0; i < jumlah; i++) c.toArray(isi, i * 3);
    g.setAttribute('color', new THREE.BufferAttribute(isi, 3));
    return g;
  });
  return mergeGeometries(semua);
}

export const geser = (bagian: Bagian[], x: number, y: number, z: number): Bagian[] =>
  bagian.map(([g, warna, p = [0, 0, 0], rot]) => [g, warna, [p[0] + x, p[1] + y, p[2] + z], rot]);

const KAYU = '#b98a5a';
const KAYU_TUA = '#8f673f';
const PUTIH = '#f4f5f6';
const LOGAM = '#8d97a3';

function meja(lebar: number): Bagian[] {
  const kaki = [-0.24, 0.24].flatMap((x) => [-1, 1].map((s) => [x, s * (lebar / 2 - 0.05)] as const));
  return [
    [kotak(0.56, 0.05, lebar), KAYU, [0, 0.74, 0]],
    ...kaki.map(([x, z]): Bagian => [kotak(0.05, 0.72, 0.05), '#4a5461', [x, 0.36, z]]),
    [kotak(0.02, 0.26, 0.42), '#2a323d', [-0.12, 0.93, 0], [0, 0, 0.2]],
    [kotak(0.28, 0.02, 0.42), '#59636f', [0.05, 0.78, 0]],
    // Kursi didorong masuk, supaya tidak menabrak kamar mandi di kamar yang sempit.
    [kotak(0.42, 0.05, 0.42), '#4f6fa8', [0.5, 0.45, 0]],
    [kotak(0.05, 0.42, 0.4), '#4f6fa8', [0.7, 0.72, 0]],
    [tabung(0.03, 0.03, 0.42, 10), '#4a5461', [0.5, 0.22, 0]],
    [tabung(0.2, 0.22, 0.03), '#4a5461', [0.5, 0.02, 0]],
  ];
}

/** Titik asal: tengah alas. Untuk barang di dinding: tengah barang. Untuk kamar mandi: pojok kanan belakang. */
const PERABOT: Record<Bentuk, () => Bagian[]> = {
  kasur: () => [
    [kotak(1, 0.22, 2), KAYU_TUA, [0, 0.13, 0]],
    [kotak(0.96, 0.2, 1.94), PUTIH, [0, 0.34, 0]],
    [kotak(0.99, 0.07, 1.21), '#4f6fa8', [0, 0.44, 0.375]],
    [kotak(0.62, 0.12, 0.36), '#ffffff', [0, 0.49, -0.7]],
    [kotak(1, 0.75, 0.06), KAYU_TUA, [0, 0.38, -1]],
  ],
  lemari: () => [
    [kotak(0.55, 1.9, 1), KAYU, [0, 0.95, 0]],
    [kotak(0.02, 1.74, 0.46), '#cda06f', [0.28, 0.97, -0.24]],
    [kotak(0.02, 1.74, 0.46), '#cda06f', [0.28, 0.97, 0.24]],
    [kotak(0.04, 0.2, 0.025), LOGAM, [0.3, 1, -0.05]],
    [kotak(0.04, 0.2, 0.025), LOGAM, [0.3, 1, 0.05]],
  ],
  meja: () => meja(1.1),
  meja_lebar: () => meja(1.7),
  ac: () => [
    [kotak(0.24, 0.3, 0.9), PUTIH],
    [kotak(0.02, 0.05, 0.8), '#5d6874', [0.12, -0.09, 0]],
    [kotak(0.02, 0.02, 0.06), '#35a06a', [0.12, 0.07, 0.36]],
  ],
  kipas: () => [
    [kotak(0.1, 0.24, 0.14), PUTIH, [-0.05, -0.08, 0]],
    [tabung(0.05, 0.05, 0.2), LOGAM, [0.06, 0, 0], [0, 0, Math.PI / 2]],
    [new THREE.TorusGeometry(0.25, 0.015, 8, 28), '#5d6874', [0.17, 0, 0], [0, Math.PI / 2, 0]],
    ...[0, 1, 2].map((i): Bagian => [kotak(0.015, 0.4, 0.1), '#6f93c4', [0.16, 0, 0], [(i * Math.PI) / 3, 0, 0.12]]),
  ],
  kamar_mandi: () => [
    [kotak(1.2, 0.03, 1.3), '#a9c4cf', [-0.6, 0.015, 0.65]],
    [kotak(0.06, 1.15, 1.3), '#dfe6ea', [-1.2, 0.575, 0.65]],
    [kotak(0.55, 1.15, 0.06), '#dfe6ea', [-0.27, 0.575, 1.3]],
    [tabung(0.17, 0.13, 0.36), '#ffffff', [-0.3, 0.2, 0.42]],
    [kotak(0.36, 0.34, 0.16), '#ffffff', [-0.3, 0.52, 0.12]],
    [tabung(0.19, 0.19, 0.04), '#eef1f3', [-0.3, 0.4, 0.42]],
    [tabung(0.17, 0.13, 0.28), '#3f7fc1', [-0.92, 0.17, 0.36]],
    [tabung(0.02, 0.02, 0.22, 10), LOGAM, [-0.92, 0.72, 0.11], [Math.PI / 2, 0, 0]],
    [kotak(0.03, 0.09, 0.03), LOGAM, [-0.92, 0.67, 0.21]],
    [tabung(0.015, 0.015, 1, 8), LOGAM, [-0.7, 1.4, 0.05]],
    [tabung(0.09, 0.05, 0.05), LOGAM, [-0.7, 1.9, 0.14], [0.5, 0, 0]],
  ],
  lampu: () => [
    [kotak(0.12, 0.2, 0.05), LOGAM, [0, 0, 0.025]],
    [new THREE.SphereGeometry(0.12, 18, 14), '#fff3c9', [0, 0.05, 0.15]],
  ],
};

const tersimpan = new Map<Bentuk, THREE.BufferGeometry>();

/** Dibuat sekali, lalu dipakai bersama oleh semua kamar. */
export function bentukPerabot(b: Bentuk): THREE.BufferGeometry {
  let g = tersimpan.get(b);
  if (!g) {
    g = gabung(PERABOT[b]());
    g.computeBoundingBox();
    tersimpan.set(b, g);
  }
  return g;
}
