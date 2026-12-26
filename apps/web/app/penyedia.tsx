'use client';

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState } from 'react';

export function Penyedia({ children }: { children: React.ReactNode }) {
  const [klien] = useState(() => new QueryClient({ defaultOptions: { queries: { retry: 1 } } }));
  return <QueryClientProvider client={klien}>{children}</QueryClientProvider>;
}
