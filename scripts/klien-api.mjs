// Membuat klien frontend dari spesifikasi API Rust.
// Dengan --cek, skrip gagal bila klien yang tersimpan sudah tidak cocok.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { AKAR, gagal, jalankan } from './umum.mjs';

const WEB = join(AKAR, 'apps/web');
const SPESIFIKASI = join(WEB, 'openapi.json');
const KLIEN = join(WEB, 'lib/api');

function potret() {
  try {
    const berkas = readdirSync(KLIEN, { recursive: true, withFileTypes: true })
      .filter((b) => b.isFile())
      .map((b) => join(b.parentPath, b.name))
      .sort();
    return [SPESIFIKASI, ...berkas].map((b) => `${b}\n${readFileSync(b, 'utf8')}`).join('\n');
  } catch {
    return '';
  }
}

const sebelum = potret();
const { stdout } = jalankan('cargo', ['run', '--quiet', '-p', 'kos-api', '--', 'openapi'], {
  stdio: ['ignore', 'pipe', 'inherit'],
  encoding: 'utf8',
});
writeFileSync(SPESIFIKASI, stdout);
jalankan('pnpm', ['--filter', '@kos/alat-klien-api', 'exec', 'openapi-ts', '--silent']);

if (potret() === sebelum) console.log('✓ Klien API cocok dengan backend.');
else if (process.argv.includes('--cek'))
  gagal('Klien API tidak cocok dengan backend. Jalankan "pnpm api:klien", lalu simpan perubahannya.');
else console.log('✓ Klien API diperbarui.');
