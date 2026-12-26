// Mengubah struktur tabel di database yang tertulis di .env.local, yaitu production.
// --ya melewati pertanyaan, dipakai CI pada database sementaranya.
import { createInterface } from 'node:readline/promises';
import { jalankan, migrasiTertunda, muatDatabase } from './umum.mjs';

const server = muatDatabase();
jalankan('cargo', ['build', '--quiet', '-p', 'kos-api']);
const tertunda = migrasiTertunda();

console.log(`Database: ${server}`);
console.log(tertunda.length ? `Akan diterapkan:\n  ${tertunda.join('\n  ')}` : 'Tidak ada perubahan tabel aplikasi.');

if (tertunda.length && !process.argv.includes('--ya')) {
  const tanya = createInterface({ input: process.stdin, output: process.stdout });
  const jawaban = await tanya.question('\nIni mengubah database production. Ketik "ya" untuk lanjut: ');
  tanya.close();
  if (jawaban.trim().toLowerCase() !== 'ya') {
    console.log('Dibatalkan. Tidak ada yang berubah.');
    process.exit(1);
  }
}

console.log(`\nTitik pemulihan: ${new Date().toISOString()}`);
console.log('Bila hasilnya salah, pulihkan ke waktu itu lewat Neon → Backup & Restore.\n');
jalankan('target/debug/kos-api', ['migrasi']);
