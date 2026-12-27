import type { NextConfig } from 'next';

const config: NextConfig = {
  cacheComponents: true,
  partialPrefetching: true,
  reactCompiler: true,
  poweredByHeader: false,
  agentRules: false,
  // Tombolnya menutupi navigasi bawah di layar HP. Galat tetap muncul.
  devIndicators: false,
  experimental: {
    agentUpgrade: false,
    // Halaman kos menunggu data akun di browser, sehingga pemeriksaan ini selalu gagal di sana
    // dan lapisan peringatannya menutupi halaman saat pengembangan.
    instantInsights: { validationLevel: 'manual-warning' },
  },
  // Satu domain untuk halaman dan API. Di Vercel, vercel.json yang membagi keduanya.
  async rewrites() {
    if (process.env.VERCEL) return [];
    return [{ source: '/api/:path*', destination: `${process.env.API_URL ?? 'http://127.0.0.1:8080'}/api/:path*` }];
  },
};

export default config;
