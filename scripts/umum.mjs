import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const AKAR = fileURLToPath(new URL('..', import.meta.url));

/** Jalankan perintah sampai selesai dan hentikan skrip bila gagal. */
export function jalankan(perintah, argumen, opsi = {}) {
  const hasil = spawnSync(perintah, argumen, { cwd: AKAR, stdio: 'inherit', ...opsi });
  if (hasil.error?.code === 'ENOENT')
    gagal(`Program "${perintah}" belum terpasang. Lihat bagian Persiapan di README.md.`);
  if (hasil.status !== 0) gagal(`Gagal: ${perintah} ${argumen.join(' ')}`);
  return hasil;
}

export function gagal(pesan) {
  console.error(`\n✗ ${pesan}`);
  process.exit(1);
}

/** Baca alamat database dan kembalikan nama servernya. Alamat lengkap berisi kata sandi, jadi tidak pernah dicetak. */
export function muatDatabase() {
  const berkas = join(AKAR, '.env.local');
  if (!process.env.DATABASE_URL && existsSync(berkas)) process.loadEnvFile(berkas);
  if (!process.env.DATABASE_URL)
    gagal('DATABASE_URL belum diisi. Salin .env.example menjadi .env.local, lalu isi dari Vercel → Storage.');
  try {
    return new URL(process.env.DATABASE_URL).hostname;
  } catch {
    return gagal('DATABASE_URL bukan alamat database yang sah.');
  }
}

/** Nama migrasi yang belum diterapkan. */
export function migrasiTertunda() {
  const { stdout } = jalankan('target/debug/kos-api', ['migrasi-tertunda'], {
    stdio: ['ignore', 'pipe', 'inherit'],
    encoding: 'utf8',
  });
  return stdout.split('\n').filter(Boolean);
}
