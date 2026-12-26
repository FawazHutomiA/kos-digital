import test from 'node:test';
import assert from 'node:assert/strict';
import { seed } from '../src/data.js';
import * as L from '../src/logic.js';
import { jawab, bacaNominal } from '../src/ai.js';

const today = '2026-03-01';
const state = () => seed(today);
const A = state().aturan;
const inv = (jatuhTempo, x = {}) => ({ jatuhTempo, jumlah: 1000000, dibayar: null, denda: 0, ...x });

test('denda: tenggang, per hari, dan batas maksimum', () => {
  assert.equal(L.denda(inv(L.addDays(today, -3)), today, A), 0);
  assert.equal(L.denda(inv(L.addDays(today, -4)), today, A), 10000);
  assert.equal(L.denda(inv(L.addDays(today, -100)), today, A), 150000);
  assert.equal(L.denda(inv(L.addDays(today, 5)), today, A), 0);
  assert.equal(L.denda(inv(L.addDays(today, -100), { dibayar: today, denda: 20000 }), today, A), 20000);
});

test('status kamar pada batas tanggal', () => {
  const r = (n) => ({ penghuni: {}, tagihan: [inv(L.addDays(today, n))] });
  assert.equal(L.statusKamar(r(-1), today), 'menunggak');
  assert.equal(L.statusKamar(r(0), today), 'segera');
  assert.equal(L.statusKamar(r(7), today), 'segera');
  assert.equal(L.statusKamar(r(8), today), 'lunas');
  assert.equal(L.statusKamar({ penghuni: null, tagihan: [] }, today), 'kosong');
});

test('bulan depan menjaga tanggal tagih', () => {
  assert.equal(L.bulanDepan('2026-01-31'), '2026-02-28');
  assert.equal(L.bulanDepan('2026-02-28', 31), '2026-03-31');
  assert.equal(L.bulanDepan('2026-12-15'), '2027-01-15');
  assert.equal(L.bulanDepan('2028-01-30'), '2028-02-29');
});

test('tagihan bulanan dilengkapi otomatis', () => {
  const s = state();
  const r = s.kamar[0];
  let n = 0;
  const id = () => `x${n++}`;
  r.harga = 990000;
  r.penghuni = { nama: 'A', masuk: '2025-12-10', kontrakSelesai: null, hariTagih: 10 };
  r.tagihan = [inv('2025-12-10', { id: 'a' })];
  assert.equal(L.lengkapiTagihan(r, s, today, id), true);
  assert.deepEqual(r.tagihan.map((t) => t.jatuhTempo), ['2025-12-10', '2026-01-10', '2026-02-10', '2026-03-10']);
  assert.equal(r.tagihan.at(-1).jumlah, 990000);
  assert.equal(L.lengkapiTagihan(r, s, today, id), false);
  r.tagihan.at(-1).dibayar = today;
  L.lengkapiTagihan(r, s, today, id);
  assert.equal(r.tagihan.at(-1).jatuhTempo, '2026-04-10');
  r.tagihan.at(-1).dibayar = today;
  r.penghuni.kontrakSelesai = '2026-05-01';
  assert.equal(L.lengkapiTagihan(r, s, today, id), false);
});

test('tunggakan data contoh dan ringkasan', () => {
  const s = L.ringkasan(state(), today);
  // 102: 950.000 + 9 hari denda; 205: 1.000.000 + denda maksimum
  assert.equal(s.tunggakan, 950000 + 90000 + 1000000 + 150000);
  assert.equal(s.terisi, 8);
  assert.equal(s.laba, s.masuk - s.keluar);
});

test('membaca nominal', () => {
  const n = (t) => bacaNominal(t)?.jumlah;
  assert.equal(n('beli sapu 45rb'), 45000);
  assert.equal(n('bayar listrik Rp450.000'), 450000);
  assert.equal(n('beli kasur 1,5 juta'), 1500000);
  assert.equal(n('beli pompa 1.5jt'), 1500000);
  assert.equal(n('beli lampu kamar 103 50rb'), 50000);
  assert.equal(n('beli lampu kamar A12 50rb'), 50000);
  assert.equal(n('lihat kamar 103'), undefined);
});

test('AI simulasi mengarah ke tampilan yang benar', () => {
  const s = state();
  assert.deepEqual(jawab('Siapa yang menunggak?', s, today).sorot, ['205', '102']);
  assert.deepEqual(jawab('siapa belum bayar', s, today).sorot, ['205', '102']);
  assert.equal(jawab('Kamar mana paling boros perawatan?', s, today).tuju, '#/kamar/204/ac');
  assert.equal(jawab('buka kamar 103', s, today).tuju, '#/kamar/103');
  assert.equal(jawab('kamar kosong', s, today).sorot.length, 2);
  assert.match(jawab('kamar 999', s, today).teks, /tidak ada/);
  s.kamar[2].nomor = 'A1';
  assert.equal(jawab('buka kamar a1', s, today).tuju, '#/kamar/103');
  assert.equal(jawab('A1 gimana', s, today).tuju, '#/kamar/103');
});

test('pengeluaran selalu minta konfirmasi dan pembayaran sewa ditolak lewat chat', () => {
  const s = state();
  const a = jawab('Catat beli sapu 45rb', s, today);
  assert.deepEqual(a.aksi[0].data, { jumlah: 45000, catatan: 'beli sapu' });
  assert.equal(s.pengeluaran.length, 3);
  assert.equal(jawab('kamar 102 sudah bayar 950.000', s, today).aksi, undefined);
});
