import type { Metadata } from 'next';
import { Ukur } from './ukur';

export const metadata: Metadata = { title: 'Uji 3D', robots: { index: false } };

/** Dibuka di ponsel sungguhan untuk mengukur kelancaran. Tidak memakai data siapa pun, jadi tidak perlu masuk. */
export default function UjiTigaD() {
  return (
    <>
      <h1 className="font-bold text-2xl">Uji kelancaran 3D</h1>
      <p className="mt-1 mb-4 text-redam">
        Bangunan contoh dengan 100 kamar. Tekan Mulai ukur, lalu biarkan layar selama lima detik.
      </p>
      <Ukur />
    </>
  );
}
