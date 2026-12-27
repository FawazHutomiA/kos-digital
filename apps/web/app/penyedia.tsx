'use client';

import { MutationCache, QueryCache, QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { kodeGalat } from '@/lib/klien';
import { siapkanPekerja } from '@/lib/push';
import { KUNCI_SAYA } from '@/lib/saya';

export function Penyedia({ children }: { children: React.ReactNode }) {
  const [klien] = useState(buatKlien);
  useEffect(siapkanPekerja, []);
  return <QueryClientProvider client={klien}>{children}</QueryClientProvider>;
}

/** Sesi yang dicabut di mana pun langsung mengembalikan pengguna ke halaman masuk. */
function buatKlien() {
  const onError = (galat: unknown) => {
    if (kodeGalat(galat) === 'belum_masuk') klien.setQueryData(KUNCI_SAYA, null);
  };
  const klien: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      // Hanya gangguan yang layak dicoba lagi. Penolakan akan tetap ditolak.
      queries: { retry: (kali, galat) => kali < 1 && [undefined, 'layanan_terganggu'].includes(kodeGalat(galat)) },
    },
  });
  return klien;
}
