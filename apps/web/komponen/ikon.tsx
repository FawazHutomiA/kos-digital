const BENTUK = {
  centang: 'M4 12.5l5 5L20 6.5',
  jam: 'M12 7v5l3 2M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z',
  seru: 'M12 8v5m0 3.5v.01M12 3l9.5 17h-19z',
  pintu: 'M6 21V3h12v18M3 21h18M14.5 12v.01',
  kunciPas:
    'M14.5 6.5a4 4 0 0 1 5-1.5l-2.6 2.6 1.5 1.5L21 6.5a4 4 0 0 1-5.4 4.9L8 19a2 2 0 0 1-3-3l7.6-7.6a4 4 0 0 1 1.9-1.9z',
} as const;

export type NamaIkon = keyof typeof BENTUK;

export function Ikon({ nama }: { nama: NamaIkon }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      className="size-4 flex-none fill-none stroke-current stroke-2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={BENTUK[nama]} />
    </svg>
  );
}
