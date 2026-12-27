const JAM = new Intl.DateTimeFormat('id-ID', {
  dateStyle: 'medium',
  timeStyle: 'medium',
  timeZone: 'Asia/Jakarta',
});

const SINGKAT = new Intl.DateTimeFormat('id-ID', {
  dateStyle: 'medium',
  timeStyle: 'short',
  timeZone: 'Asia/Jakarta',
});

/** Tanpa detik, untuk kabar dan pengumuman. */
export const waktuSingkat = (iso: string) => `${SINGKAT.format(new Date(iso))} WIB`;

export const waktuWib = (iso: string) => `${JAM.format(new Date(iso))} WIB`;
