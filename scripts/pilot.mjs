// Untuk admin platform: angka pemakaian 30 hari terakhir per kos. Hanya membaca.
import { jalankan, muatDatabase } from './umum.mjs';

const server = muatDatabase();
jalankan('cargo', ['build', '--quiet', '-p', 'kos-api']);
console.log(`Database: ${server}\n`);
jalankan('target/debug/kos-api', ['pemakaian']);
