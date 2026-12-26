// Untuk admin platform: tautan kata sandi baru bagi owner yang lupa.
// Pastikan dulu bahwa yang meminta memang pemilik akunnya.
import { gagal, jalankan, muatDatabase } from './umum.mjs';

const identitas = process.argv[2];
if (!identitas) gagal('Isi email atau nomor HP. Contoh: pnpm akun:tautan-sandi nama@contoh.com');
const server = muatDatabase();
jalankan('cargo', ['build', '--quiet', '-p', 'kos-api']);
const { stdout } = jalankan('target/debug/kos-api', ['tautan-sandi', identitas], {
  stdio: ['ignore', 'pipe', 'inherit'],
  encoding: 'utf8',
});
const web = process.env.ALAMAT_WEB ?? 'https://tom-kos.vercel.app';
console.log(`Database: ${server}`);
console.log(`Berlaku 1 hari dan satu kali pakai:\n${web}/sandi-baru#${stdout.trim()}`);
