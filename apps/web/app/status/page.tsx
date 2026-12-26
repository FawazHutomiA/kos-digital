import type { Metadata } from 'next';
import { connection } from 'next/server';
import { Suspense } from 'react';
import { status } from '@/lib/api';
import { klienServer, pesanGalat } from '@/lib/klien';
import { StatusSistem } from './status-sistem';

export const metadata: Metadata = { title: 'Status sistem' };

export default function StatusHalaman() {
  return (
    <>
      <h1 className="font-bold text-2xl">Status sistem</h1>
      <p className="mt-1 mb-6 text-redam">Dibaca dari PostgreSQL lewat API Rust, dan diperbarui setiap 10 detik.</p>
      <Suspense fallback={<Memuat />}>
        <Isi />
      </Suspense>
    </>
  );
}

async function Isi() {
  await connection();
  const { data, error } = await status({ client: klienServer(), cache: 'no-store' });
  return <StatusSistem awal={data} galatAwal={data ? undefined : pesanGalat(error)} />;
}

function Memuat() {
  return (
    <div role="status" className="h-52 animate-pulse rounded-xl border border-garis bg-kertas">
      <span className="sr-only">Memuat status sistem</span>
    </div>
  );
}
