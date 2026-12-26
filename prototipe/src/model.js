// Bentuk data kos: membuat, mengubah, memindahkan versi lama, memeriksa cadangan, dan menata perabot.
import { ITEMS, HARGA_BARU, ATURAN_AWAL, TIPE_CONTOH } from './data.js';
import { hargaKamar, tipeKamar, keluhanAktif } from './logic.js';

export const BATAS = { lantai: 4, kamar: 10, tipe: 8, lebar: [2.4, 6], panjang: [2.4, 7] };
export const idBaru = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 8);

const kosongBarang = (keys) => Object.fromEntries(keys.map((k) => [k, { dipasang: null, servis: [] }]));
export const kamarLantai = (state, f) => state.kamar.filter((r) => r.lantai === f);

function nomorBebas(state, f) {
  for (let i = 1; ; i++) {
    const n = String((f + 1) * 100 + i);
    if (!state.kamar.some((r) => r.nomor === n)) return n;
  }
}
export function tambahKamar(state, f) {
  const lantai = kamarLantai(state, f);
  if (lantai.length >= BATAS.kamar) return `Maksimal ${BATAS.kamar} kamar per lantai.`;
  const tipe = tipeKamar(lantai.at(-1) ?? { tipe: state.tipe[0].id }, state);
  state.kamar.push({
    id: idBaru(), nomor: nomorBebas(state, f), lantai: f, tipe: tipe.id, harga: null,
    barang: kosongBarang(tipe.barang), penghuni: null, tagihan: [], keluhan: [],
  });
  return null;
}
/** Alasan kamar tidak boleh dihapus, atau null. */
export const halanganHapus = (room) => (room.penghuni ? `Kamar ${room.nomor} masih dihuni ${room.penghuni.nama}. Catat penghuni keluar dulu.` : null);
export const punyaRiwayat = (room) => room.keluhan.length > 0 || Object.values(room.barang).some((b) => b.servis.length);
export function hapusKamar(state, room) {
  // Biaya servis tetap dihitung di keuangan walau kamarnya dihapus.
  for (const [key, b] of Object.entries(room.barang)) {
    for (const s of b.servis) state.pengeluaran.push({ id: idBaru(), tanggal: s.tanggal, jumlah: s.biaya, catatan: `${ITEMS[key].nama} ${room.nomor}: ${s.catatan}`.slice(0, 200) });
  }
  state.kamar.splice(state.kamar.indexOf(room), 1);
}

export function buatKos({ nama, lantai, kamar, lebar, panjang, harga, barang }) {
  const state = {
    versi: 2, kos: { nama, lantai }, aturan: { ...ATURAN_AWAL }, hargaBaru: { ...HARGA_BARU },
    tipe: [{ id: idBaru(), nama: 'Standar', lebar, panjang, harga, barang }], kamar: [], arsip: [], pengeluaran: [],
  };
  for (let f = 0; f < lantai; f++) for (let i = 0; i < kamar; i++) tambahKamar(state, f);
  return state;
}

/** Samakan daftar barang kamar dengan tipenya. Riwayat barang yang dilepas tetap disimpan. */
export function samakanBarang(state) {
  for (const r of state.kamar) for (const k of tipeKamar(r, state).barang) r.barang[k] ??= { dipasang: null, servis: [] };
}
/** Keluhan terbuka pada barang yang akan hilang, atau null. */
export function keluhanTerhalang(rooms, barang) {
  for (const r of rooms) {
    const k = keluhanAktif(r).find((x) => !barang.includes(x.barang));
    if (k) return `Kamar ${r.nomor} masih punya keluhan ${ITEMS[k.barang].nama}. Selesaikan dulu.`;
  }
  return null;
}

export function penghuniKeluar(state, room) {
  for (const t of room.tagihan) if (t.dibayar) state.arsip.push({ ...t, nomor: room.nomor, nama: room.penghuni.nama });
  room.tagihan = [];
  room.penghuni = null;
}

export function migrasi(s) {
  if (s?.versi !== 1) return s;
  return {
    versi: 2, kos: { nama: 'Kos Melati', lantai: 2 }, aturan: { ...ATURAN_AWAL }, hargaBaru: { ...HARGA_BARU },
    tipe: structuredClone(TIPE_CONTOH), arsip: [], pengeluaran: s.pengeluaran,
    kamar: s.kamar.map(({ tipe, layout, harga, penghuni, ...r }) => {
      const t = TIPE_CONTOH.find((x) => x.nama === tipe);
      return {
        ...r, nomor: r.id, tipe: t.id, harga: harga === t.harga ? null : harga,
        penghuni: penghuni ? { ...penghuni, hariTagih: Number(r.tagihan.at(-1).jatuhTempo.slice(8)) } : null,
      };
    }),
  };
}

// ---------- Pemeriksaan ----------
export const NOMOR = /^[A-Za-z0-9-]{1,6}$/;
const ID = /^[\w-]{1,40}$/;
const isTgl = (x) => typeof x === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(x) && !Number.isNaN(Date.parse(x));
const isUang = (x) => Number.isFinite(x) && x >= 0 && x <= 1e10;
const isTeks = (x, n) => typeof x === 'string' && x.trim().length > 0 && x.length <= n;
const dalam = (x, [a, b]) => Number.isFinite(x) && x >= a && x <= b;
const isBarang = (a) => Array.isArray(a) && new Set(a).size === a.length && a.every((k) => Object.hasOwn(ITEMS, k));

/** Benar jika isi file cadangan aman dipakai. */
export function sah(s) {
  try {
    const isTagihan = (t) => ID.test(t.id) && isTgl(t.jatuhTempo) && isUang(t.jumlah) && isUang(t.denda) && (t.dibayar === null || isTgl(t.dibayar));
    const unik = (a) => new Set(a).size === a.length;
    return s.versi === 2 && isTeks(s.kos.nama, 60) && Number.isInteger(s.kos.lantai) && dalam(s.kos.lantai, [1, BATAS.lantai])
      && dalam(s.aturan.tenggang, [0, 60]) && isUang(s.aturan.dendaPerHari) && isUang(s.aturan.dendaMaks)
      && Object.keys(ITEMS).every((k) => isUang(s.hargaBaru[k]))
      && dalam(s.tipe.length, [1, BATAS.tipe]) && unik(s.tipe.map((t) => t.id))
      && s.tipe.every((t) => ID.test(t.id) && isTeks(t.nama, 30) && dalam(t.lebar, BATAS.lebar) && dalam(t.panjang, BATAS.panjang) && isUang(t.harga) && isBarang(t.barang))
      && s.arsip.every((t) => isTagihan(t) && isTeks(t.nama, 60))
      && s.pengeluaran.every((p) => ID.test(p.id) && isTgl(p.tanggal) && isUang(p.jumlah) && isTeks(p.catatan, 400))
      && unik(s.kamar.map((r) => r.id)) && unik(s.kamar.map((r) => r.nomor.toLowerCase()))
      && Array.from({ length: s.kos.lantai }, (_, f) => kamarLantai(s, f).length).every((n) => n >= 1 && n <= BATAS.kamar)
      && s.kamar.every((r) => {
        const t = tipeKamar(r, s);
        return ID.test(r.id) && NOMOR.test(r.nomor) && Number.isInteger(r.lantai) && r.lantai >= 0 && r.lantai < s.kos.lantai && t
          && isUang(hargaKamar(r, s)) && isBarang(Object.keys(r.barang)) && t.barang.every((k) => r.barang[k])
          && Object.values(r.barang).every((b) => (b.dipasang === null || isTgl(b.dipasang)) && b.servis.every((x) => isTgl(x.tanggal) && isUang(x.biaya) && isTeks(x.catatan, 400)))
          && r.tagihan.every(isTagihan)
          && r.keluhan.every((k) => ID.test(k.id) && Object.hasOwn(r.barang, k.barang) && isTeks(k.isi, 300) && isTgl(k.tanggal) && ['baru', 'dikerjakan', 'selesai'].includes(k.status))
          && (r.penghuni === null || (isTeks(r.penghuni.nama, 60) && isTgl(r.penghuni.masuk) && (r.penghuni.kontrakSelesai === null || isTgl(r.penghuni.kontrakSelesai)) && dalam(r.penghuni.hariTagih, [1, 31]) && r.tagihan.length > 0));
      });
  } catch { return false; }
}

// ---------- Tata letak ----------
// Panjang tiap barang sepanjang dinding (meter). Pintu di pojok kiri belakang butuh ruang ayun.
const PANJANG = { mandi: 1.35, lemari: 1.0, meja: 1.1, mejaLebar: 1.7, kasur: 2.06 };
const NAMA = { mejaLebar: 'meja' };
const PINTU = 0.85, SELA = 0.02;

export function susunan(barang, layout) {
  if (layout === 'kerja') return [...barang.filter((k) => k !== 'meja'), 'mejaLebar'];
  if (layout === 'dua') return [...barang.filter((k) => k !== 'meja' && k !== 'kasur'), 'kasur', 'kasur'];
  return barang;
}

/** Tata barang di dinding kiri dan kanan. x: -w/2..w/2, z: -d/2 (pintu)..d/2. */
export function tata(w, d, jenis) {
  const kolom = { L: [], R: [] }, sisa = { L: d - PINTU - 0.03, R: d - 0.05 };
  const tidakMuat = [];
  const taruh = (j, urutan) => {
    const s = urutan.find((k) => sisa[k] + 1e-9 >= PANJANG[j] + SELA);
    if (!s) return tidakMuat.push(NAMA[j] ?? j);
    kolom[s].push(j);
    sisa[s] -= PANJANG[j] + SELA;
  };
  const ada = (j) => jenis.includes(j);
  if (ada('mandi')) taruh('mandi', ['R']);
  const kasur = jenis.filter((j) => j === 'kasur').length;
  if (kasur) taruh('kasur', ['R', 'L']);
  if (kasur > 1) taruh('kasur', w >= 2.65 && !kolom.L.includes('kasur') ? ['L'] : []);
  for (const j of ['lemari', 'meja', 'mejaLebar']) if (ada(j)) taruh(j, ['L', 'R']);

  const posisi = [];
  const urut = ['mandi', 'lemari', 'meja', 'mejaLebar', 'kasur'];
  for (const s of ['L', 'R']) {
    let z = -d / 2 + (s === 'L' ? PINTU : 0.05);
    const tanda = s === 'L' ? -1 : 1;
    for (const j of kolom[s].sort((a, b) => urut.indexOf(a) - urut.indexOf(b))) {
      const p = PANJANG[j];
      if (j === 'mandi') posisi.push({ nama: 'mandi', jenis: j, pos: [w / 2 - 0.05, 0, -d / 2 + 0.05], rot: 0 });
      else posisi.push({ nama: NAMA[j] ?? j, jenis: j, pos: [tanda * (w / 2 - (j === 'kasur' ? 0.57 : 0.35)), 0, z + p / 2], rot: s === 'R' && j !== 'kasur' ? Math.PI : 0 });
      z += p + SELA;
    }
  }
  if (ada('lampu')) posisi.push({ nama: 'lampu', jenis: 'lampu', pos: [-w / 2 + 1.38, 2.1, -d / 2 + 0.05], rot: 0 });
  if (ada('ac')) posisi.push({ nama: 'ac', jenis: 'ac', pos: [-w / 2 + 0.19, 2.35, d / 2 - 1.05], rot: 0 });
  if (ada('kipas')) posisi.push({ nama: 'kipas', jenis: 'kipas', pos: [-w / 2 + 0.15, 2.25, d / 2 - (ada('ac') ? 0.3 : 1.05)], rot: 0 });
  return { posisi, tidakMuat };
}
