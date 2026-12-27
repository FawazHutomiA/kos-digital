import type { ComponentProps } from 'react';

const RAGAM = {
  utama: 'border-aksen bg-aksen text-white not-disabled:hover:bg-aksen-tua',
  biasa: 'border-garis bg-kertas text-tinta not-disabled:hover:border-redam',
  bahaya: 'border-menunggak bg-kertas text-menunggak not-disabled:hover:bg-menunggak-muda',
};

export type RagamTombol = keyof typeof RAGAM;

export const kelasTombol = (ragam: RagamTombol = 'biasa') =>
  `inline-flex min-h-11 items-center justify-center gap-2 rounded-lg border px-4 font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-55 ${RAGAM[ragam]}`;

type Props = ComponentProps<'button'> & { ragam?: RagamTombol; sibuk?: boolean };

/** Saat sibuk tombol tidak bisa ditekan lagi, supaya tidak ada kiriman ganda. */
export function Tombol({ ragam = 'biasa', sibuk = false, disabled, className = '', children, ...sisa }: Props) {
  return (
    <button
      type="button"
      {...sisa}
      disabled={disabled || sibuk}
      aria-busy={sibuk || undefined}
      className={`${kelasTombol(ragam)} ${className}`}
    >
      {sibuk && (
        <span
          aria-hidden="true"
          className="size-4 animate-spin rounded-full border-2 border-current border-r-transparent"
        />
      )}
      {children}
    </button>
  );
}
