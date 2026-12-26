const JAM = new Intl.DateTimeFormat('id-ID', {
  dateStyle: 'medium',
  timeStyle: 'medium',
  timeZone: 'Asia/Jakarta',
});

export const waktuWib = (iso: string) => `${JAM.format(new Date(iso))} WIB`;
