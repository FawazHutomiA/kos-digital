import type { MetadataRoute } from 'next';

export default function manifest(): MetadataRoute.Manifest {
  return {
    id: '/',
    name: 'Tom Kos',
    short_name: 'Tom Kos',
    description: 'Kamar, tagihan, dan laporan kos Anda.',
    lang: 'id',
    start_url: '/kos',
    scope: '/',
    display: 'standalone',
    background_color: '#f3f5f8',
    theme_color: '#ffffff',
    icons: [
      { src: '/ikon/192.png', sizes: '192x192', type: 'image/png' },
      { src: '/ikon/512.png', sizes: '512x512', type: 'image/png' },
      { src: '/ikon/maskable.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
    ],
  };
}
