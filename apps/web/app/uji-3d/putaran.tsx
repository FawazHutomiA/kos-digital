'use client';

import { useFrame, useThree } from '@react-three/fiber';
import { useEffect, useRef } from 'react';
import Kanvas, { type PropsKanvas } from '@/komponen/kos3d/kanvas';

const LAMA = 5_000;
/** Lebih lambat dari 30 gambar per detik. */
const TERLAMBAT = 1000 / 30 + 1;

export type Hasil = { fps: number; terlambat: number; perintah: number; segitiga: number; hemat: boolean };

type Props = Omit<PropsKanvas, 'letak' | 'children'> & { jalan: boolean; onHasil: (h: Hasil) => void };

export default function KanvasUkur({ jalan, onHasil, ...sisa }: Props) {
  const kamar = sisa.denah.lantai.flatMap((l) => l.kamar).find((k) => k.id === sisa.pilihan.kamar);
  return (
    <Kanvas {...sisa} letak={kamar?.letak ?? []}>
      {jalan && <Putaran onHasil={onHasil} />}
    </Kanvas>
  );
}

/** Memutar bangunan seperti digeser jari, sambil menghitung gambar yang benar-benar selesai. */
function Putaran({ onHasil }: { onHasil: (h: Hasil) => void }) {
  const invalidate = useThree((s) => s.invalidate);
  const catatan = useRef<{ mulai: number; lalu: number; gambar: number; terlambat: number } | null>(null);
  useEffect(() => invalidate(), [invalidate]);
  useFrame(({ gl, controls }) => {
    const kini = performance.now();
    invalidate();
    if (!catatan.current) {
      catatan.current = { mulai: kini, lalu: kini, gambar: 0, terlambat: 0 };
      return;
    }
    const c = catatan.current;
    const kendali = controls as unknown as { setAzimuthalAngle: (sudut: number) => void };
    // Bolak-balik, supaya kamera kembali ke tempat semula.
    kendali.setAzimuthalAngle(0.3 + Math.sin(((kini - c.mulai) / LAMA) * Math.PI * 2) * 0.9);
    c.gambar++;
    if (kini - c.lalu > TERLAMBAT) c.terlambat++;
    c.lalu = kini;
    if (kini - c.mulai < LAMA) return;
    catatan.current = null;
    onHasil({
      fps: Math.round((c.gambar * 1000) / (kini - c.mulai)),
      terlambat: Math.round((c.terlambat / c.gambar) * 100),
      perintah: gl.info.render.calls,
      segitiga: gl.info.render.triangles,
      hemat: !gl.shadowMap.enabled,
    });
  });
  return null;
}
