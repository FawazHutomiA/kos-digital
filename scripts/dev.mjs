// Satu perintah untuk menjalankan API dan web di komputer ini.
// Datanya dibaca dan ditulis langsung ke database di .env.local, yaitu production.
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { AKAR, gagal, jalankan, migrasiTertunda, muatDatabase } from './umum.mjs';

const server = muatDatabase();
process.env.ALAMAT_API ??= '127.0.0.1:8080';
process.env.API_URL ??= `http://${process.env.ALAMAT_API}`;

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

jalankan('cargo', ['build', '-p', 'kos-api']);
if (migrasiTertunda().length) gagal('Struktur tabel belum sesuai dengan kode ini. Jalankan "pnpm db:migrasi" dulu.');

const proses = [mulai('api', 'target/debug/kos-api', []), mulai('web', 'pnpm', ['--filter', '@kos/web', 'dev'])];
console.log(`\n  Database: ${server}`);
console.log('  Buka http://localhost:3100 · tekan Ctrl+C untuk berhenti\n');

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
