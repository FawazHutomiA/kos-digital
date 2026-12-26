import test from 'node:test';
import assert from 'node:assert/strict';
import { seed, LAYOUTS } from '../src/data.js';
import * as M from '../src/model.js';
import { ringkasan } from '../src/logic.js';

const today = '2026-03-01';
const SEMUA = ['ac', 'kasur', 'lemari', 'meja', 'mandi', 'lampu'];
const baru = (x = {}) => M.buatKos({ nama: 'Kos Uji', lantai: 3, kamar: 4, lebar: 3, panjang: 4, harga: 1e6, barang: SEMUA, ...x });

test('data contoh dan kos baru lolos pemeriksaan', () => {
  assert.ok(M.sah(seed(today)));
  const s = baru();
  assert.ok(M.sah(s));
  assert.equal(s.kamar.length, 12);
  assert.deepEqual(M.kamarLantai(s, 2).map((r) => r.nomor), ['301', '302', '303', '304']);
  assert.ok(M.sah(JSON.parse(JSON.stringify(s))));
});

test('cadangan rusak ditolak', () => {
  const ubah = (f) => { const s = seed(today); f(s); return M.sah(s); };
  assert.equal(M.sah(null), false);
  assert.equal(M.sah({}), false);
  assert.equal(ubah((s) => { s.kamar[0].tipe = 'x'; }), false);
  assert.equal(ubah((s) => { s.kamar[1].nomor = '101'; }), false);
  assert.equal(ubah((s) => { s.kamar[0].id = '"><img>'; }), false);
  assert.equal(ubah((s) => { s.kamar[0].tagihan[0].jumlah = '1'; }), false);
  assert.equal(ubah((s) => { s.kos.lantai = 3; }), false);
});

test('batas kamar per lantai, nomor tidak bentrok', () => {
  const s = baru({ lantai: 1, kamar: 9 });
  s.kamar[0].nomor = 'A1';
  assert.equal(M.tambahKamar(s, 0), null);
  assert.equal(s.kamar.at(-1).nomor, '101');
  assert.match(M.tambahKamar(s, 0), /Maksimal/);
});

test('hapus kamar dan penghuni keluar tidak mengubah keuangan', () => {
  const s = seed(today);
  const a = ringkasan(s, today);
  assert.match(M.halanganHapus(s.kamar[0]), /masih dihuni/);
  M.hapusKamar(s, s.kamar.find((r) => r.id === '203'));
  M.penghuniKeluar(s, s.kamar[0]);
  const b = ringkasan(s, today);
  assert.equal(b.masuk, a.masuk);
  assert.equal(b.keluar, a.keluar);
  assert.ok(M.sah(s));
});

test('migrasi versi 1', () => {
  const v1 = {
    versi: 1, pengeluaran: [],
    kamar: ['101', '201'].map((id, i) => ({
      id, lantai: i, tipe: 'AC', harga: 1550000, layout: 'satu', penghuni: { nama: 'A', masuk: today, kontrakSelesai: today },
      tagihan: [{ id: 't', jatuhTempo: '2026-02-17', jumlah: 1, dibayar: null, denda: 0 }], keluhan: [],
      barang: Object.fromEntries(SEMUA.map((k) => [k, { dipasang: today, servis: [] }])),
    })),
  };
  const s = M.migrasi(v1);
  assert.ok(M.sah(s));
  assert.equal(s.kamar[0].harga, 1550000);
  assert.equal(s.kamar[0].penghuni.hariTagih, 17);
});

// Ukuran alas tiap barang: [setengah lebar x, setengah panjang z]
const ALAS = { lemari: [0.28, 0.5], meja: [0.28, 0.55], mejaLebar: [0.28, 0.85], kasur: [0.5, 1.03] };
test('perabot tidak keluar kamar dan tidak bertabrakan, di semua ukuran', () => {
  for (let w = 2.4; w <= 6; w += 0.3) for (let d = 2.4; d <= 7; d += 0.3) for (const l of Object.keys(LAYOUTS)) {
    const { posisi } = M.tata(w, d, M.susunan(SEMUA, l));
    const kotak = posisi.flatMap((p) => {
      if (p.jenis === 'mandi') return [[w / 2 - 1.28, w / 2, -d / 2, -d / 2 + 1.38]];
      const a = ALAS[p.jenis];
      return a ? [[p.pos[0] - a[0], p.pos[0] + a[0], p.pos[2] - a[1], p.pos[2] + a[1]]] : [];
    });
    kotak.forEach((a, i) => {
      assert.ok(a[0] >= -w / 2 - 1e-6 && a[1] <= w / 2 + 1e-6 && a[2] >= -d / 2 - 1e-6 && a[3] <= d / 2 + 1e-6, `keluar ${w}x${d} ${l}`);
      kotak.slice(i + 1).forEach((b) => assert.ok(a[1] <= b[0] + 1e-6 || b[1] <= a[0] + 1e-6 || a[3] <= b[2] + 1e-6 || b[3] <= a[2] + 1e-6, `tabrakan ${w}x${d} ${l}`));
    });
  }
  assert.deepEqual(M.tata(3, 4, SEMUA).tidakMuat, []);
  assert.deepEqual(M.tata(3, 4, M.susunan(SEMUA, 'dua')).tidakMuat, []);
  assert.deepEqual(M.tata(3, 3, SEMUA).tidakMuat, ['meja']);
});
