import { defineConfig } from '@hey-api/openapi-ts';

// Paket ini terpisah karena generatornya belum mendukung TypeScript 7.
// Kode yang dihasilkan tetap diperiksa dengan TypeScript 7 milik apps/web.
export default defineConfig({
  input: '../../apps/web/openapi.json',
  output: { path: '../../apps/web/lib/api', postProcess: [] },
  plugins: ['@hey-api/client-fetch', '@hey-api/typescript', '@hey-api/sdk'],
});
