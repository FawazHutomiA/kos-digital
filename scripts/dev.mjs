// Satu perintah untuk menjalankan semuanya: database, penyimpanan file, API, worker, dan web.
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { AKAR, gagal, jalankan } from './umum.mjs';

if (!existsSync(join(AKAR, '.env'))) {
  copyFileSync(join(AKAR, '.env.example'), join(AKAR, '.env'));
  console.log('✓ .env dibuat dari .env.example');
}
process.loadEnvFile(join(AKAR, '.env'));

const bebas = (port, host) =>
  new Promise((beri) => {
    const s = createServer()
      .once('error', () => beri(false))
      .once('listening', () => s.close(() => beri(true)));
    s.listen(port, host);
  });
const [hostApi, portApi] = process.env.ALAMAT_API.split(':');
if (!(await bebas(Number(portApi), hostApi))) gagal(`Port ${portApi} untuk API sedang dipakai program lain.`);
if (!(await bebas(3100))) gagal('Port 3100 untuk web sedang dipakai program lain.');

jalankan('docker', ['compose', 'up', '--detach', '--wait']);
jalankan('cargo', ['build', '--workspace']);
jalankan('target/debug/kos-api', ['migrasi']);

const proses = [
  mulai('api', 'target/debug/kos-api', []),
  mulai('worker', 'target/debug/kos-worker', []),
  mulai('web', 'pnpm', ['--filter', '@kos/web', 'dev']),
];
console.log('\n  Buka http://localhost:3100 · tekan Ctrl+C untuk berhenti\n');

function mulai(nama, perintah, argumen) {
  // Grup proses sendiri, supaya anak-anaknya ikut berhenti.
  const p = spawn(perintah, argumen, { cwd: AKAR, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  const awalan = `${nama.padEnd(6)} │ `;
  for (const aliran of [p.stdout, p.stderr]) {
    let sisa = '';
    aliran.setEncoding('utf8').on('data', (teks) => {
      const baris = (sisa + teks).split('\n');
      sisa = baris.pop();
      for (const b of baris) console.log(awalan + b);
    });
  }
  p.on('error', (e) => berhenti(`${nama} tidak bisa dijalankan: ${e.message}`));
  p.on('exit', (kode) => berhenti(`${nama} berhenti dengan kode ${kode}`));
  return p;
}

let sedangBerhenti = false;
function berhenti(sebab) {
  if (sedangBerhenti) return;
  sedangBerhenti = true;
  if (sebab) console.error(`\n✗ ${sebab}. Semua proses dihentikan.`);
  const hidup = proses.filter((p) => p.exitCode === null && p.pid);
  for (const p of hidup) {
    try {
      process.kill(-p.pid, 'SIGTERM');
    } catch {
      // Proses sudah berhenti lebih dulu.
    }
  }
  Promise.all(hidup.map((p) => new Promise((beri) => p.once('close', beri)))).then(() => process.exit(sebab ? 1 : 0));
  setTimeout(() => process.exit(1), 8000).unref();
}
process.on('SIGINT', () => berhenti());
process.on('SIGTERM', () => berhenti());
