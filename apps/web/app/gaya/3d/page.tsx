import type { Metadata } from 'next';
import { Panggung } from './panggung';

export const metadata: Metadata = { title: 'Percobaan 3D' };

export default function Percobaan3d() {
  return (
    <>
      <h1 className="font-bold text-2xl">Percobaan 3D</h1>
      <p className="mt-1 mb-4 text-redam">
        Klik kamar untuk mengganti statusnya. Bangunan sungguhan dikerjakan di Sprint 3.
      </p>
      <Panggung />
    </>
  );
}
