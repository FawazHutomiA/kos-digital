// Perabot dari bentuk dasar. Tiap barang digabung jadi satu mesh agar ringan di HP.
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

export const vertexMat = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85 });
export const vertexMatPilih = new THREE.MeshStandardMaterial({
  vertexColors: true, roughness: 0.85, emissive: 0x3d5bd9, emissiveIntensity: 0.38,
});

export function gabung(parts) {
  const geos = parts.map(([geo, color, pos = [0, 0, 0], rot = [0, 0, 0]]) => {
    const g = geo.index ? geo.toNonIndexed() : geo.clone();
    g.deleteAttribute('uv');
    g.applyMatrix4(new THREE.Matrix4().compose(
      new THREE.Vector3(...pos), new THREE.Quaternion().setFromEuler(new THREE.Euler(...rot)), new THREE.Vector3(1, 1, 1),
    ));
    const c = new THREE.Color(color);
    const n = g.attributes.position.count;
    const arr = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) c.toArray(arr, i * 3);
    g.setAttribute('color', new THREE.BufferAttribute(arr, 3));
    return g;
  });
  return mergeGeometries(geos);
}
export const box = (x, y, z) => new THREE.BoxGeometry(x, y, z);
export const cyl = (r1, r2, h, s = 20) => new THREE.CylinderGeometry(r1, r2, h, s);

const KAYU = '#b98a5a', KAYU2 = '#8f673f', PUTIH = '#f4f5f6', LOGAM = '#8d97a3';

// Titik asal tiap barang: tengah alas (lantai), kecuali barang dinding: tengah barang.
const BUILD = {
  kasur: () => gabung([
    [box(1.0, 0.22, 2.0), KAYU2, [0, 0.13, 0]],
    [box(0.96, 0.2, 1.94), PUTIH, [0, 0.34, 0]],
    [box(0.99, 0.07, 1.2), '#4f6fa8', [0, 0.44, 0.37]],
    [box(0.62, 0.12, 0.36), '#ffffff', [0, 0.49, -0.7]],
    [box(1.0, 0.75, 0.06), KAYU2, [0, 0.38, -1.0]],
  ]),
  lemari: () => gabung([
    [box(0.55, 1.9, 1.0), KAYU, [0, 0.95, 0]],
    [box(0.02, 1.74, 0.46), '#cda06f', [0.28, 0.97, -0.24]],
    [box(0.02, 1.74, 0.46), '#cda06f', [0.28, 0.97, 0.24]],
    [box(0.04, 0.2, 0.025), LOGAM, [0.3, 1.0, -0.05]],
    [box(0.04, 0.2, 0.025), LOGAM, [0.3, 1.0, 0.05]],
  ]),
  meja: () => meja(1.1),
  mejaLebar: () => meja(1.7),
  ac: () => gabung([
    [box(0.24, 0.3, 0.9), PUTIH, [0, 0, 0]],
    [box(0.02, 0.05, 0.8), '#5d6874', [0.12, -0.09, 0]],
    [box(0.02, 0.02, 0.06), '#35a06a', [0.125, 0.07, 0.36]],
  ]),
  kipas: () => gabung([
    [box(0.1, 0.24, 0.14), PUTIH, [-0.05, -0.08, 0]],
    [cyl(0.05, 0.05, 0.2), LOGAM, [0.06, 0, 0], [0, 0, Math.PI / 2]],
    [new THREE.TorusGeometry(0.25, 0.015, 8, 28), '#5d6874', [0.17, 0, 0], [0, Math.PI / 2, 0]],
    ...[0, 1, 2].map((i) => [box(0.015, 0.4, 0.1), '#6f93c4', [0.16, 0, 0], [(i * Math.PI) / 3, 0, 0.12]]),
  ]),
  // Kamar mandi: titik asal di pojok belakang kanan kamar.
  mandi: () => gabung([
    [box(1.2, 0.03, 1.3), '#a9c4cf', [-0.6, 0.015, 0.65]],
    [box(0.06, 1.15, 1.3), '#dfe6ea', [-1.2, 0.575, 0.65]],
    [box(0.55, 1.15, 0.06), '#dfe6ea', [-0.27, 0.575, 1.3]],
    [cyl(0.17, 0.13, 0.36), '#ffffff', [-0.3, 0.2, 0.42]],
    [box(0.36, 0.34, 0.16), '#ffffff', [-0.3, 0.52, 0.12]],
    [cyl(0.19, 0.19, 0.04), '#eef1f3', [-0.3, 0.4, 0.42]],
    [cyl(0.17, 0.13, 0.28), '#3f7fc1', [-0.92, 0.17, 0.36]],
    [cyl(0.02, 0.02, 0.22, 10), LOGAM, [-0.92, 0.72, 0.11], [Math.PI / 2, 0, 0]],
    [box(0.03, 0.09, 0.03), LOGAM, [-0.92, 0.67, 0.21]],
    [cyl(0.015, 0.015, 1.0, 8), LOGAM, [-0.7, 1.4, 0.05]],
    [cyl(0.09, 0.05, 0.05), LOGAM, [-0.7, 1.9, 0.14], [0.5, 0, 0]],
  ]),
  lampu: () => gabung([
    [box(0.12, 0.2, 0.05), LOGAM, [0, 0, 0.025]],
    [new THREE.SphereGeometry(0.12, 18, 14), '#fff3c9', [0, 0.05, 0.15]],
  ]),
};
function meja(w) {
  const k = [[-0.24, -w / 2 + 0.05], [0.24, -w / 2 + 0.05], [-0.24, w / 2 - 0.05], [0.24, w / 2 - 0.05]];
  return gabung([
    [box(0.56, 0.05, w), KAYU, [0, 0.74, 0]],
    ...k.map(([x, z]) => [box(0.05, 0.72, 0.05), '#4a5461', [x, 0.36, z]]),
    [box(0.02, 0.26, 0.42), '#2a323d', [-0.12, 0.93, 0], [0, 0, 0.2]],
    [box(0.28, 0.02, 0.42), '#59636f', [0.05, 0.78, 0]],
    [box(0.42, 0.05, 0.42), '#4f6fa8', [0.6, 0.45, 0]],
    [box(0.05, 0.42, 0.4), '#4f6fa8', [0.8, 0.72, 0]],
    [cyl(0.03, 0.03, 0.42, 10), '#4a5461', [0.6, 0.22, 0]],
    [cyl(0.2, 0.22, 0.03), '#4a5461', [0.6, 0.02, 0]],
  ]);
}

const cache = new Map();
export function geo(jenis) {
  if (!cache.has(jenis)) {
    const g = BUILD[jenis]();
    g.computeBoundingBox();
    cache.set(jenis, g);
  }
  return cache.get(jenis);
}
