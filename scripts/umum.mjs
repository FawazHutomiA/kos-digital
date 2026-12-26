import { spawnSync } from 'node:child_process';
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
