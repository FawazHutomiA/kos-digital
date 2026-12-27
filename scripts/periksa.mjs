// Pemeriksaan CI yang tidak membutuhkan database, dalam urutan dari yang paling cepat.
// Uji yang membutuhkan database hanya berjalan di CI, pada database sementara.
// Dengan begitu uji tidak pernah menyentuh production.
import { jalankan } from './umum.mjs';

const WEB = ['--filter', '@kos/web'];
const LANGKAH = [
  ['Format dan lint web', 'pnpm', ['exec', 'biome', 'ci', '.']],
  ['Format Rust', 'cargo', ['fmt', '--all', '--check']],
  ['Lint Rust', 'cargo', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']],
  ['Klien API cocok', 'node', ['scripts/klien-api.mjs', '--cek']],
  ['Tipe TypeScript', 'pnpm', [...WEB, 'tipe']],
  ['Uji web', 'pnpm', [...WEB, 'uji']],
  ['Uji aturan bisnis', 'cargo', ['test', '-p', 'kos-domain', '-p', 'kos-ai', '--quiet']],
  ['Build web', 'pnpm', [...WEB, 'build']],
];

for (const [nama, perintah, argumen] of LANGKAH) {
  console.log(`\n── ${nama}`);
  jalankan(perintah, argumen);
}
console.log('\n✓ Semua pemeriksaan lolos.');
