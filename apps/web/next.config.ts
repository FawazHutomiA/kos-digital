import type { NextConfig } from 'next';

/**
 * Halaman hanya boleh memuat dan menghubungi domainnya sendiri. Next.js menulis
 * skrip kecil di dalam halaman yang disiapkan lebih dulu, jadi skrip di dalam
 * halaman masih diizinkan.
 */
const ISI_YANG_BOLEH = [
  "default-src 'self'",
  `script-src 'self' 'unsafe-inline'${process.env.NODE_ENV === 'development' ? " 'unsafe-eval'" : ''}`,
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' blob: data:",
  "font-src 'self' data:",
  "worker-src 'self' blob:",
  "frame-ancestors 'none'",
  "object-src 'none'",
  "base-uri 'self'",
  "form-action 'self'",
].join('; ');

const KEAMANAN = {
  'Content-Security-Policy': ISI_YANG_BOLEH,
  'Strict-Transport-Security': 'max-age=63072000',
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), microphone=(), geolocation=(), payment=(), usb=()',
};

const config: NextConfig = {
  cacheComponents: true,
  partialPrefetching: true,
  reactCompiler: true,
  poweredByHeader: false,
  agentRules: false,
  // Pengubah ukuran gambar menjawab 404 di Vercel saat web dan API dibagi lewat `services`.
  images: { unoptimized: true },
  // Tombolnya menutupi navigasi bawah di layar HP. Galat tetap muncul.
  devIndicators: false,
  experimental: {
    agentUpgrade: false,
    // Halaman kos menunggu data akun di browser, sehingga pemeriksaan ini selalu gagal di sana
    // dan lapisan peringatannya menutupi halaman saat pengembangan.
    instantInsights: { validationLevel: 'manual-warning' },
  },
  async headers() {
    const headers = Object.entries(KEAMANAN).map(([key, value]) => ({ key, value }));
    return [{ source: '/:path*', headers }];
  },
  // Satu domain untuk halaman dan API. Di Vercel, vercel.json yang membagi keduanya.
  async rewrites() {
    if (process.env.VERCEL) return [];
    return [{ source: '/api/:path*', destination: `${process.env.API_URL ?? 'http://127.0.0.1:8080'}/api/:path*` }];
  },
};

export default config;
