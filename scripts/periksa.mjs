// Semua pemeriksaan yang dijalankan CI, dalam urutan dari yang paling cepat.
// Butuh database: docker compose up -d --wait db
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { AKAR, jalankan } from './umum.mjs';

if (existsSync(join(AKAR, '.env'))) process.loadEnvFile(join(AKAR, '.env'));

const WEB = ['--filter', '@kos/web'];
const LANGKAH = [
  ['Format dan lint web', 'pnpm', ['exec', 'biome', 'ci', '.']],
  ['Format Rust', 'cargo', ['fmt', '--all', '--check']],
  ['Lint Rust', 'cargo', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']],
  ['Klien API cocok', 'node', ['scripts/klien-api.mjs', '--cek']],
  ['Tipe TypeScript', 'pnpm', [...WEB, 'tipe']],
  ['Uji web', 'pnpm', [...WEB, 'uji']],
  ['Uji Rust', 'cargo', ['test', '--workspace', '--quiet']],
  ['Build web', 'pnpm', [...WEB, 'build']],
];

for (const [nama, perintah, argumen] of LANGKAH) {
  console.log(`\n── ${nama}`);
  jalankan(perintah, argumen);
}
console.log('\n✓ Semua pemeriksaan lolos.');
