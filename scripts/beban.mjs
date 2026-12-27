// Uji beban API pada database sementara di komputer yang sama. Tidak pernah ke
// production: isinya data tiruan, dan bebannya mengganggu pengguna sungguhan.
//
// Targetnya dari KONSEP bagian 12: 95% permintaan selesai di bawah 300 ms.
import { spawn } from 'node:child_process';
import { join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { AKAR, gagal, muatDatabase } from './umum.mjs';

const angka = (nama, bawaan) => Number(process.env[nama] ?? bawaan);
const KOS = angka('BEBAN_KOS', 10);
const KAMAR_PER_LANTAI = 20;
const LANTAI = 5;
const TERISI = 60;
const PENGGUNA = angka('BEBAN_PENGGUNA', 20);
const DETIK = angka('BEBAN_DETIK', 30);
const BATAS_MS = 300;
/** Jeda antar-permintaan seorang pengguna. Orang sungguhan jauh lebih lambat. */
const JEDA_MS = 250;

const server = muatDatabase();
if (!['127.0.0.1', 'localhost'].includes(server)) {
  gagal('Uji beban ditolak: DATABASE_URL harus database sementara di komputer yang sama, bukan production.');
}
const alamat = process.env.BEBAN_API ?? '127.0.0.1:8092';
const api = spawn(process.env.BEBAN_PROGRAM ?? join(AKAR, 'target/debug/kos-api'), [], {
  cwd: AKAR,
  env: { ...process.env, ALAMAT_API: alamat, RUST_LOG: 'error' },
  stdio: ['ignore', 'ignore', 'inherit'],
});
process.on('exit', () => api.kill());

const waktu = new Map();
const gagalnya = new Map();
let mengukur = false;

async function kirim(cookie, metode, path, isi, nama) {
  const mulai = performance.now();
  const r = await fetch(`http://${alamat}/api/v1${path}`, {
    method: metode,
    headers: { 'content-type': 'application/json', ...(cookie && { cookie }) },
    body: isi === undefined ? undefined : JSON.stringify(isi),
  });
  const teks = await r.text();
  if (mengukur && nama) {
    if (!waktu.has(nama)) waktu.set(nama, []);
    waktu.get(nama).push(performance.now() - mulai);
    if (!r.ok) gagalnya.set(`${nama} ${r.status}`, (gagalnya.get(`${nama} ${r.status}`) ?? 0) + 1);
  } else if (!r.ok) {
    throw new Error(`${metode} ${path} menjawab ${r.status}: ${teks.slice(0, 300)}`);
  }
  return { cookie: r.headers.get('set-cookie')?.split(';')[0], isi: teks ? JSON.parse(teks) : null };
}

async function siapkanKos(nomor) {
  const email = `beban${Date.now()}-${nomor}@uji.test`;
  const akun = { nama: 'Beban', email, kata_sandi: 'rahasia-untuk-beban', organisasi: `Kos ${nomor}` };
  const { cookie } = await kirim('', 'POST', '/auth/daftar', akun);
  const saya = (await kirim(cookie, 'GET', '/auth/saya')).isi;
  const pangkal = `/organisasi/${saya.organisasi[0].id}`;
  const panduan = {
    nama: 'Melati',
    zona_waktu: 'wib',
    jumlah_lantai: LANTAI,
    kamar_per_lantai: KAMAR_PER_LANTAI,
    lebar_cm: 300,
    panjang_cm: 400,
    harga: 1_500_000,
    barang: ['kasur', 'lemari', 'ac', 'lampu'],
  };
  const properti = (await kirim(cookie, 'POST', `${pangkal}/properti`, panduan)).isi.id;
  const { kamar } = (await kirim(cookie, 'GET', `${pangkal}/properti/${properti}`)).isi;
  // Tiga bulan lalu, supaya setiap kontrak punya beberapa tagihan.
  const mulai = new Date(Date.now() - 90 * 86_400_000).toISOString().slice(0, 10);
  const kontrak = [];
  for (const k of kamar.slice(0, TERISI)) {
    const isi = {
      kamar: k.id,
      penghuni: null,
      data_penghuni: { nama: `Penghuni ${k.nomor}`, nomor_hp: '0812 3456 7890', wali: null },
      setuju_data: true,
      mulai,
      sampai: null,
      periode_bulan: 1,
      tanggal_tagih: null,
      harga: null,
      jaminan: 500_000,
    };
    kontrak.push((await kirim(cookie, 'POST', `${pangkal}/kontrak`, isi)).isi.id);
  }
  return { cookie, pangkal, properti, kamar: kamar.map((k) => k.id), kontrak };
}

const pilih = (daftar) => daftar[Math.floor(Math.random() * daftar.length)];
const bulan = new Date().toISOString().slice(0, 7);
/** Bobotnya meniru pemakaian owner: lebih banyak membuka daripada menulis. */
const TINDAKAN = [
  [6, 'akun saya', () => ['GET', '/auth/saya']],
  [6, 'kotak masuk', (k) => ['GET', `${k.pangkal}/notifikasi`]],
  [4, 'daftar properti', (k) => ['GET', `${k.pangkal}/properti`]],
  [6, 'bangunan 100 kamar', (k) => ['GET', `${k.pangkal}/properti/${k.properti}`]],
  [6, 'rincian kamar', (k) => ['GET', `${k.pangkal}/kamar/${pilih(k.kamar)}`]],
  [4, 'daftar penghuni', (k) => ['GET', `${k.pangkal}/kontrak`]],
  [4, 'rincian kontrak', (k) => ['GET', `${k.pangkal}/kontrak/${pilih(k.kontrak)}`]],
  [4, 'daftar tagihan', (k) => ['GET', `${k.pangkal}/tagihan`]],
  [4, 'buku tagihan', (k) => ['GET', `${k.pangkal}/kontrak/${pilih(k.kontrak)}/tagihan`]],
  [3, 'daftar keluhan', (k) => ['GET', `${k.pangkal}/keluhan`]],
  [2, 'laporan bulanan', (k) => ['GET', `${k.pangkal}/laporan?bulan=${bulan}`]],
  [
    3,
    'catat pembayaran',
    (k) => [
      'POST',
      `${k.pangkal}/kontrak/${pilih(k.kontrak)}/pembayaran`,
      {
        kunci: crypto.randomUUID(),
        jumlah: 1000,
        tanggal: new Date(Date.now() - 86_400_000).toISOString().slice(0, 10),
        metode: 'tunai',
        berkas: null,
      },
    ],
  ],
].flatMap(([bobot, nama, buat]) => Array(bobot).fill([nama, buat]));

const tidur = (ms) => new Promise((beri) => setTimeout(beri, ms));
for (let i = 0; ; i++) {
  if (
    await fetch(`http://${alamat}/api/v1/hidup`).then(
      (r) => r.ok,
      () => false,
    )
  )
    break;
  if (i > 60) gagal('API tidak menyala.');
  await tidur(250);
}
console.log(`Menyiapkan ${KOS} kos, masing-masing ${LANTAI * KAMAR_PER_LANTAI} kamar dan ${TERISI} penghuni`);
const semua = [];
for (let i = 0; i < KOS; i += 5) {
  const sebagian = Array.from({ length: Math.min(5, KOS - i) }, (_, n) => siapkanKos(i + n));
  semua.push(...(await Promise.all(sebagian)));
}
// Panggilan pertama menerbitkan tagihan dan membuka koneksi, jadi tidak ikut diukur.
for (const k of semua) await kirim(k.cookie, 'GET', `${k.pangkal}/tagihan`);

console.log(`Mengukur ${PENGGUNA} pengguna bersamaan selama ${DETIK} detik`);
mengukur = true;
const akhir = Date.now() + DETIK * 1000;
await Promise.all(
  Array.from({ length: PENGGUNA }, async (_, n) => {
    const k = semua[n % semua.length];
    await tidur(Math.random() * JEDA_MS);
    while (Date.now() < akhir) {
      const [nama, buat] = pilih(TINDAKAN);
      const [metode, path, isi] = buat(k);
      await kirim(k.cookie, metode, path, isi, nama).catch((e) => {
        gagalnya.set(`${nama} ${e.message}`, (gagalnya.get(`${nama} ${e.message}`) ?? 0) + 1);
      });
      await tidur(JEDA_MS * (0.5 + Math.random()));
    }
  }),
);

const persentil = (urut, p) => urut[Math.min(urut.length - 1, Math.floor(urut.length * p))];
const baris = (nama, w) => {
  const urut = w.toSorted((a, b) => a - b);
  return {
    permintaan: nama,
    jumlah: w.length,
    'p50 ms': Math.round(persentil(urut, 0.5)),
    'p95 ms': Math.round(persentil(urut, 0.95)),
    'terlama ms': Math.round(urut.at(-1)),
  };
};
const gabungan = baris('SEMUA', [...waktu.values()].flat());
console.table([...[...waktu].map(([n, w]) => baris(n, w)).sort((a, b) => b['p95 ms'] - a['p95 ms']), gabungan]);
console.log(`${Math.round(gabungan.jumlah / DETIK)} permintaan per detik`);
if (gagalnya.size) gagal(`Ada permintaan yang gagal: ${[...gagalnya].map(([n, j]) => `${n} (${j})`).join(', ')}`);
if (gabungan['p95 ms'] >= BATAS_MS)
  gagal(`95% permintaan selesai dalam ${gabungan['p95 ms']} ms, batasnya ${BATAS_MS}.`);
console.log(`\n✓ 95% permintaan selesai dalam ${gabungan['p95 ms']} ms, batasnya ${BATAS_MS} ms.`);
process.exit(0);
