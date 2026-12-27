// Jadikan sebuah akun admin platform, atau cabut dengan --cabut.
// Admin bisa mengesahkan pembayaran langganan, jadi berikan hanya kepada tim sendiri.
import { gagal, jalankan, muatDatabase } from './umum.mjs';

const [identitas, ...pilihan] = process.argv.slice(2);
if (!identitas || pilihan.some((p) => p !== '--cabut')) {
  gagal('Isi email atau nomor HP akunnya. Contoh: pnpm akun:admin nama@contoh.com');
}
console.log(`Database: ${muatDatabase()}`);
jalankan('cargo', ['build', '--quiet', '-p', 'kos-api']);
jalankan('target/debug/kos-api', ['admin', identitas, ...pilihan]);
