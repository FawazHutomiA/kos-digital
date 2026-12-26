'use client';

import { OrbitControls } from '@react-three/drei';
import { Canvas } from '@react-three/fiber';

const WARNA = { lunas: '#3f9d6b', segera: '#d29a1e', menunggak: '#cf4a36', kosong: '#97a1ae' };

export default function Kamar({ status, onKlik }: { status: keyof typeof WARNA; onKlik: () => void }) {
  return (
    // "demand" berarti gambar hanya dihitung ulang saat ada perubahan.
    <Canvas frameloop="demand" camera={{ position: [4, 3.4, 5], fov: 42 }} aria-label="Satu kamar 3D">
      <ambientLight intensity={1.6} />
      <directionalLight position={[4, 6, 3]} intensity={2} />
      <mesh onClick={onKlik} position={[0, -0.05, 0]}>
        <boxGeometry args={[3, 0.1, 3.5]} />
        <meshStandardMaterial color={WARNA[status]} />
      </mesh>
      <mesh position={[0, 1, -1.7]}>
        <boxGeometry args={[3, 2, 0.1]} />
        <meshStandardMaterial color="#f4f1ea" />
      </mesh>
      <mesh position={[-1.45, 1, 0]}>
        <boxGeometry args={[0.1, 2, 3.5]} />
        <meshStandardMaterial color="#ebe6dc" />
      </mesh>
      <mesh position={[-0.75, 0.25, -0.6]}>
        <boxGeometry args={[1.1, 0.5, 2]} />
        <meshStandardMaterial color="#6d86b8" />
      </mesh>
      <OrbitControls enablePan={false} minDistance={4} maxDistance={9} maxPolarAngle={1.45} />
    </Canvas>
  );
}
