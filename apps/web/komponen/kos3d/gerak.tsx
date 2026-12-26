import { useFrame, useThree } from '@react-three/fiber';
import { type RefObject, useLayoutEffect, useRef } from 'react';
import * as THREE from 'three';
import type { Denah, KamarDenah, Pilihan } from '@/lib/denah';
import { RUANG, TINGKAT } from './struktur';

const LAMA = 750;
/** Di bawah ini gerakan terasa tersendat, dan mutu gambar diturunkan. */
const FPS_MINIMAL = 30;

type Kendali = {
  target: THREE.Vector3;
  enabled: boolean;
  minDistance: number;
  maxDistance: number;
  update: () => void;
};

type Animasi = {
  mulai: number;
  lama: number;
  gambar: number;
  kamera: [THREE.Vector3, THREE.Vector3];
  target: [THREE.Vector3, THREE.Vector3];
  tinggi: [number, number][];
  terlihat: boolean[];
};

export type Panggung = {
  /** Kelompok tiap lantai dari bawah, lalu atap. Tingginya diatur di sini, bukan oleh React. */
  grup: RefObject<(THREE.Group | null)[]>;
  bergerak: RefObject<boolean>;
};

/** Letak kamera yang memuat semua yang dipilih, untuk ukuran layar apa pun. */
function tujuan(denah: Denah, pilihan: Pilihan, kamar: KamarDenah | undefined, aspek: number, fov: number) {
  const tan = Math.tan(THREE.MathUtils.degToRad(fov / 2));
  const jarak = (w: number, h: number, tambah: number) => Math.max(h / 2 / tan, w / 2 / (tan * aspek)) + tambah;
  let target: THREE.Vector3;
  let sudut: [putar: number, angkat: number, jauh: number];
  if (kamar) {
    target = new THREE.Vector3(kamar.x, (kamar.lantai - 1) * TINGKAT + 1.05, kamar.z);
    sudut = [0.4, 0.5, jarak(kamar.lebar * 0.92 + kamar.panjang * 0.41, RUANG * 0.88 + kamar.panjang * 0.54, 1.2)];
  } else if (pilihan.lantai) {
    target = new THREE.Vector3(0, (pilihan.lantai - 1) * TINGKAT + 0.8, 0);
    sudut = [0.22, 0.62, jarak(denah.lebar + 2, denah.panjang + 3, 2.5)];
  } else {
    const tinggi = denah.lantai.length * TINGKAT;
    target = new THREE.Vector3(aspek < 1 ? 0 : 0.4, tinggi / 2, 0);
    sudut = [0.3, 0.27, jarak(denah.lebar + (aspek < 1.1 ? 1.5 : 6), tinggi + 4.5, denah.panjang / 2 + 1)];
  }
  const [putar, angkat, jauh] = sudut;
  const kamera = new THREE.Vector3(
    Math.sin(putar) * Math.cos(angkat),
    Math.sin(angkat),
    Math.cos(putar) * Math.cos(angkat),
  )
    .multiplyScalar(jauh)
    .add(target);
  return { kamera, target, jauh };
}

/** Menggerakkan kamera dan mengangkat lantai di atas yang dipilih. */
export function Gerak({
  denah,
  pilihan,
  kamar,
  grup,
  bergerak,
  ulang,
  onLambat,
}: Panggung & { denah: Denah; pilihan: Pilihan; kamar?: KamarDenah; ulang: number; onLambat: () => void }) {
  const kamera = useThree((s) => s.camera) as THREE.PerspectiveCamera;
  const kendali = useThree((s) => s.controls) as Kendali | null;
  const { width, height } = useThree((s) => s.size);
  const invalidate = useThree((s) => s.invalidate);
  const animasi = useRef<Animasi | null>(null);
  const terakhir = useRef('');
  const lantai = kamar?.lantai ?? pilihan.lantai ?? denah.lantai.length + 1;
  const kunci = `${kamar?.id}|${lantai}|${denah.lebar}|${denah.panjang}|${denah.lantai.length}|${ulang}`;

  // biome-ignore lint/correctness/useExhaustiveDependencies: `kunci` mewakili denah dan pilihan. Mengganti nama kamar tidak boleh menggerakkan kamera.
  useLayoutEffect(() => {
    if (!kendali || !width || !height) return;
    const t = tujuan(denah, pilihan, kamar, width / height, kamera.fov);
    // Saat pertama tampil dan saat ukuran layar berubah, kamera langsung berada di tempatnya.
    const langsung =
      !terakhir.current || terakhir.current === kunci || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    terakhir.current = kunci;
    // Kos bisa selebar puluhan meter, jadi dari jauh pun harus bisa didekati sampai satu kamar.
    kendali.minDistance = Math.min(t.jauh * 0.35, 8);
    kendali.maxDistance = t.jauh * 1.5;
    kendali.enabled = false;
    bergerak.current = true;
    const semua = grup.current;
    animasi.current = {
      mulai: performance.now(),
      lama: langsung ? 0 : LAMA,
      gambar: 0,
      kamera: [kamera.position.clone(), t.kamera],
      target: [kendali.target.clone(), t.target],
      tinggi: semua.map((g, i) => [g?.position.y ?? 0, i * TINGKAT + (i >= lantai ? 7 + i - lantai : 0)]),
      terlihat: semua.map((_, i) => i < lantai && !(kamar && i < kamar.lantai - 1)),
    };
    semua.forEach((g, i) => {
      if (g && i < lantai) g.visible = true;
    });
    invalidate();
  }, [kunci, kendali, kamera, width, height, invalidate]);

  useFrame(({ gl }) => {
    const a = animasi.current;
    if (!a || !kendali) return;
    const k = a.lama ? Math.min(1, (performance.now() - a.mulai) / a.lama) : 1;
    const e = 1 - (1 - k) ** 3;
    kamera.position.lerpVectors(a.kamera[0], a.kamera[1], e);
    kendali.target.lerpVectors(a.target[0], a.target[1], e);
    kamera.lookAt(kendali.target);
    const jauh = kamera.position.distanceTo(kendali.target);
    // Jarak pandang mengikuti ukuran bangunan.
    kamera.near = Math.max(0.1, jauh * 0.02);
    kamera.far = jauh * 4 + 200;
    kamera.updateProjectionMatrix();
    grup.current.forEach((g, i) => {
      const [dari, ke] = a.tinggi[i] ?? [0, 0];
      if (g) g.position.y = dari + (ke - dari) * e;
    });
    a.gambar++;
    if (k === 1) {
      grup.current.forEach((g, i) => {
        if (g) g.visible = a.terlihat[i] ?? true;
      });
      animasi.current = null;
      bergerak.current = false;
      kendali.enabled = true;
      kendali.update();
      if (a.lama && a.gambar / (a.lama / 1000) < FPS_MINIMAL) onLambat();
    }
    gl.shadowMap.needsUpdate = true;
    invalidate();
  });
  return null;
}
