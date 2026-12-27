'use client';

import { useRef } from 'react';
import { type RagamTombol, Tombol } from './tombol';

type Props = {
  tombol: string;
  judul: string;
  children: React.ReactNode;
  sibuk: boolean;
  /** `utama` untuk tindakan yang tidak merusak apa pun. */
  ragam?: RagamTombol;
  onSetuju: () => void;
};

/** Tombol untuk tindakan yang tidak bisa dibatalkan, dengan pertanyaan lebih dulu. */
export function Konfirmasi({ tombol, judul, children, sibuk, ragam = 'bahaya', onSetuju }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  return (
    <>
      <Tombol ragam={ragam} sibuk={sibuk} onClick={() => dialog.current?.showModal()}>
        {tombol}
      </Tombol>
      <dialog
        ref={dialog}
        aria-label={judul}
        className="m-auto w-[min(26rem,calc(100vw-2rem))] rounded-xl p-6 text-tinta backdrop:bg-tinta/50"
      >
        <h2 className="font-bold text-lg">{judul}</h2>
        <div className="mt-2">{children}</div>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <Tombol onClick={() => dialog.current?.close()}>Batal</Tombol>
          <Tombol
            ragam={ragam}
            onClick={() => {
              dialog.current?.close();
              onSetuju();
            }}
          >
            {tombol}
          </Tombol>
        </div>
      </dialog>
    </>
  );
}
