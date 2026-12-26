'use client';

import { OrbitControls } from '@react-three/drei';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { type RefObject, useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { NAMA_BARANG } from '@/lib/bangunan';
import { alamatPilihan, bisaDibuka, type Denah, type KamarDenah, type Pilihan } from '@/lib/denah';
import type { Letak } from '@/lib/tata';
import { Ikon } from '../ikon';
import { KePilihan } from '../ke-pilihan';
import { Dunia, kotakSentuh } from './dunia';
import { PELAT, TINGKAT } from './struktur';

/** Lebar label nomor kamar di layar. Kamar yang lebih sempit dari ini tidak diberi label, kecuali ada keluhannya. */
const LABEL_KAMAR = 34;

type Label = { teks: string; titik: THREE.Vector3; geser: string; pilihan: Pilihan; aktif?: boolean; rusak?: boolean };

export type PropsKanvas = {
  denah: Denah;
  pilihan: Pilihan;
  letak: Letak[];
  /** Dinaikkan untuk mengembalikan kamera ke tempat semula. */
  ulang?: number;
  onPilih: (p: Pilihan) => void;
  /** 3D berhenti bekerja, misalnya karena memori grafis habis. */
  onGagal: () => void;
  /** Tambahan di dalam adegan, dipakai halaman uji kecepatan. */
  children?: React.ReactNode;
};

export default function Kanvas({ denah, pilihan, letak, ulang = 0, onPilih, onGagal, children }: PropsKanvas) {
  const [hemat, setHemat] = useState(false);
  const elemen = useRef(new Map<string, HTMLElement>());
  const panggung = { grup: useRef<(THREE.Group | null)[]>([]), bergerak: useRef(true) };
  const semua = denah.lantai.flatMap((l) => l.kamar);
  const kamar = semua.find((k) => k.id === pilihan.kamar);
  const label = kamar ? labelBarang(kamar, letak, pilihan) : labelKamar(denah, pilihan);
  const terpadat = Math.max(1, ...denah.lantai.map((l) => l.kamar.length));
  const nama = kamar ? `Kamar ${kamar.nomor}` : pilihan.lantai ? `Lantai ${pilihan.lantai}` : denah.nama;
  return (
    <div className="relative size-full touch-none overflow-hidden">
      <Canvas
        // Gambar hanya dihitung ulang saat ada perubahan, supaya baterai ponsel awet.
        frameloop="demand"
        shadows={hemat ? false : 'percentage'}
        dpr={hemat ? 1 : [1, 1.75]}
        camera={{ fov: 34 }}
        role="img"
        aria-label={`Tampilan 3D ${nama}`}
        className="cursor-grab active:cursor-grabbing"
      >
        <Dunia
          denah={denah}
          pilihan={pilihan}
          kamar={kamar}
          letak={letak}
          panggung={panggung}
          bayangan={!hemat}
          ulang={ulang}
          onPilih={onPilih}
          onLambat={() => setHemat(true)}
        />
        <Penunjuk label={label} elemen={elemen} bergerak={panggung.bergerak} terpadat={kamar ? 0 : terpadat} />
        <PenjagaKonteks onGagal={onGagal} />
        <OrbitControls makeDefault dampingFactor={0.12} maxPolarAngle={Math.PI / 2 - 0.04} />
        {children}
      </Canvas>
      {/* Hanya untuk tetikus dan jari. Pilihan yang sama ada di daftar, yang bisa dipakai dengan papan ketik. */}
      <div aria-hidden="true" className="pointer-events-none absolute inset-0 overflow-hidden">
        {label.map((l) => {
          const kunci = alamatPilihan(l.pilihan);
          return (
            <KePilihan
              key={kunci}
              ref={(el) => {
                if (el) elemen.current.set(kunci, el);
                else elemen.current.delete(kunci);
              }}
              pilihan={l.pilihan}
              onPilih={onPilih}
              tabIndex={-1}
              onMouseDown={(e) => e.preventDefault()}
              style={{ visibility: 'hidden' }}
              className={`pointer-events-auto absolute top-0 left-0 flex items-center gap-1 whitespace-nowrap rounded-md px-2 py-1 font-bold text-[13px] shadow-sm ${l.aktif ? 'bg-aksen text-white' : l.rusak ? 'bg-rusak text-white' : 'bg-kertas text-tinta hover:bg-aksen-muda'}`}
            >
              {l.teks}
              {l.rusak && <Ikon nama="kunciPas" />}
            </KePilihan>
          );
        })}
      </div>
    </div>
  );
}

const labelKamar = (denah: Denah, pilihan: Pilihan): Label[] =>
  denah.lantai
    .filter((l) => !pilihan.lantai || l.nomor === pilihan.lantai)
    .flatMap((l) => l.kamar)
    .filter(bisaDibuka)
    .map((k) => ({
      teks: k.nomor,
      titik: new THREE.Vector3(k.x, (k.lantai - 1) * TINGKAT - PELAT / 2, k.z + k.panjang / 2 + 0.15),
      geser: '-50%',
      pilihan: { kamar: k.id },
      rusak: k.keluhan > 0,
    }));

function labelBarang(k: KamarDenah, letak: Letak[], pilihan: Pilihan): Label[] {
  // Dua kasur di simulasi cukup diberi satu label.
  const pertama = letak.filter((l, i) => letak.findIndex((m) => m.jenis === l.jenis) === i);
  return pertama
    .filter((l) => k.barang.includes(l.jenis))
    .map((l) => {
      const { pusat, ukuran } = kotakSentuh(l.bentuk);
      return {
        teks: NAMA_BARANG[l.jenis],
        titik: pusat
          .setY(pusat.y + ukuran.y / 2 + 0.06)
          .applyAxisAngle(new THREE.Vector3(0, 1, 0), l.rot)
          .add(new THREE.Vector3(k.x + l.pos[0], (k.lantai - 1) * TINGKAT + l.pos[1], k.z + l.pos[2])),
        geser: '-100%',
        pilihan: { kamar: k.id, barang: l.jenis },
        aktif: l.jenis === pilihan.barang,
      };
    });
}

/** Menempelkan label HTML ke titiknya di dunia 3D, tanpa merender ulang React. */
function Penunjuk({
  label,
  elemen,
  bergerak,
  terpadat,
}: {
  label: Label[];
  elemen: RefObject<Map<string, HTMLElement>>;
  bergerak: RefObject<boolean>;
  terpadat: number;
}) {
  const titik = useRef(new THREE.Vector3());
  useFrame(({ camera, size }) => {
    const rapat = terpadat > 0 && (size.width * 0.85) / terpadat < LABEL_KAMAR;
    for (const l of label) {
      const el = elemen.current.get(alamatPilihan(l.pilihan));
      if (!el) continue;
      const v = titik.current.copy(l.titik).project(camera);
      const x = ((v.x + 1) / 2) * size.width;
      const y = ((1 - v.y) / 2) * size.height;
      const tampak =
        (!rapat || l.rusak) &&
        !bergerak.current &&
        v.z < 1 &&
        x > 8 &&
        x < size.width - 8 &&
        y > 8 &&
        y < size.height - 8;
      el.style.visibility = tampak ? '' : 'hidden';
      if (!tampak) continue;
      // Di dalam kamar labelnya sedikit, jadi masih murah untuk dijaga agar tidak terpotong tepi layar.
      const tepi = terpadat > 0 ? 0 : el.offsetWidth / 2 + 4;
      const xAman = Math.min(Math.max(x, tepi), size.width - tepi);
      el.style.transform = `translate(${xAman.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, ${l.geser})`;
    }
  });
  return null;
}

function PenjagaKonteks({ onGagal }: { onGagal: () => void }) {
  const kanvas = useThree((s) => s.gl.domElement);
  useEffect(() => {
    kanvas.addEventListener('webglcontextlost', onGagal);
    return () => kanvas.removeEventListener('webglcontextlost', onGagal);
  }, [kanvas, onGagal]);
  return null;
}
