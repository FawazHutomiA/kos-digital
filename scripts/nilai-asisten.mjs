// Menilai jawaban Gemini sungguhan dengan soal di crates/api/tests/soal.
// MEMAKAI UANG bila kuncinya dari proyek yang penagihannya aktif.
// Datanya contoh di database sementara, bukan data pelanggan.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { AKAR, gagal, jalankan } from './umum.mjs';

const { values } = parseArgs({
  options: {
    model: { type: 'string' },
    batas: { type: 'string' },
    jumlah: { type: 'string', default: '1000' },
    mulai: { type: 'string', default: '1' },
    gratis: { type: 'boolean', default: false },
  },
});
if (!values.model || !(Number(values.batas) > 0)) {
  gagal('Sebutkan model dan batas biayanya, misalnya: pnpm asisten:nilai --model gemini-3.8-flash --batas 1');
}
const database = process.env.DATABASE_URL ? new URL(process.env.DATABASE_URL).hostname : '';
if (!['127.0.0.1', 'localhost'].includes(database)) {
  gagal('Ditolak: DATABASE_URL harus database sementara di komputer ini, bukan production.');
}
// Hanya mengisi yang belum ada, jadi alamat database di atas tidak tertimpa.
if (!process.env.GEMINI_API_KEY) process.loadEnvFile(join(AKAR, '.env'));

const folder = join(AKAR, 'target', 'nilai-asisten');
mkdirSync(folder, { recursive: true });
const laporan = join(folder, `${values.model}-${values.mulai}.md`);
jalankan('cargo', ['test', '-p', 'kos-api', '--test', 'soal', '--', '--ignored', '--nocapture', 'nilai_model'], {
  env: {
    ...process.env,
    GEMINI_MODEL: values.model,
    GEMINI_UJI: '',
    BATAS_DOLAR: values.batas,
    JUMLAH_SOAL: values.jumlah,
    MULAI_DARI: values.mulai,
    GRATIS: values.gratis ? 'ya' : '',
    LAPORAN: laporan,
  },
});
console.log(`Jawaban lengkapnya: ${laporan}`);
