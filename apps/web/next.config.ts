import type { NextConfig } from 'next';

const config: NextConfig = {
  cacheComponents: true,
  partialPrefetching: true,
  reactCompiler: true,
  poweredByHeader: false,
  agentRules: false,
  experimental: { agentUpgrade: false },
  // Satu domain untuk halaman dan API. Di Vercel, vercel.json yang membagi keduanya.
  async rewrites() {
    if (process.env.VERCEL) return [];
    return [{ source: '/api/:path*', destination: `${process.env.API_URL ?? 'http://127.0.0.1:8080'}/api/:path*` }];
  },
};

export default config;
