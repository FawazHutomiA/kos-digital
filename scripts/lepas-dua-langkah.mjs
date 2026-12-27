// Untuk admin platform: matikan verifikasi dua langkah milik orang yang kehilangan
// HP dan semua kode cadangannya. Pastikan dulu lewat telepon bahwa ia memang
// pemilik akunnya, karena setelah ini kata sandinya saja cukup untuk masuk.
import { gagal, jalankan, muatDatabase } from './umum.mjs';

const identitas = process.argv[2];
if (!identitas) gagal('Isi email atau nomor HP. Contoh: pnpm akun:lepas-dua-langkah nama@contoh.com');
console.log(`Database: ${muatDatabase()}`);
jalankan('cargo', ['build', '--quiet', '-p', 'kos-api']);
jalankan('target/debug/kos-api', ['lepas-dua-langkah', identitas]);
