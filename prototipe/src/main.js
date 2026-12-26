import '@fontsource-variable/plus-jakarta-sans';
import './style.css';
import { seed, ITEMS, LAYOUTS } from './data.js';
import * as L from './logic.js';
import { jawab, CONTOH } from './ai.js';
import { buatScene } from './scene.js';
import * as M from './model.js';
import { panelAtur, panelAturKamar, panelBaru, terapkan } from './atur.js';
import { esc, ikon, baris } from './util.js';

const KUNCI = { contoh: 'kos3d-contoh', sendiri: 'kos3d-sendiri', aktif: 'kos3d-aktif' };
const $ = (s) => document.querySelector(s);
const hariIni = () => L.isoToday();
const uid = M.idBaru;

// ---------- Keadaan ----------
const simpanan = { get: (k) => { try { return localStorage.getItem(k); } catch { return null; } } };
let aktif = simpanan.get(KUNCI.aktif) === 'sendiri' && baca('sendiri') ? 'sendiri' : 'contoh';
let state = muat();
let sorot = null;
let filter = 'semua';
let pesan = [];
const sim = {}; // simulasi kamar kosong, tidak disimpan

function baca(slot) {
  try {
    const s = M.migrasi(JSON.parse(simpanan.get(KUNCI[slot]) ?? (slot === 'contoh' ? simpanan.get('kos3d-v1') : null)));
    return M.sah(s) ? s : null;
  } catch { return null; }
}
function muat() {
  const s = baca(aktif) ?? seed(hariIni());
  s.kamar.forEach((r) => L.lengkapiTagihan(r, s, hariIni(), uid));
  return s;
}
function tulis() {
  try {
    localStorage.setItem(KUNCI[aktif], JSON.stringify(state));
    localStorage.setItem(KUNCI.aktif, aktif);
    $('#gagal').hidden = true;
  } catch { $('#gagal').hidden = false; }
}
function simpan() {
  state.kamar.forEach((r) => L.lengkapiTagihan(r, state, hariIni(), uid));
  tulis();
  render();
}
function pakai(slot, isi) {
  aktif = slot;
  state = isi ?? muat();
  for (const k in sim) delete sim[k];
  [pesan, sorot, filter] = [[], null, 'semua'];
  renderChat();
  simpan();
}

function rute() {
  const [a, b, c] = location.hash.replace(/^#\/?/, '').split('/');
  if (a === 'atur') {
    const k = b === 'kamar' && kamar(c);
    return { mode: 'atur', tab: ['tipe', 'kamar', 'aturan', 'baru'].includes(b) ? b : '', lantai: k ? k.lantai : 'all', kamar: k ? c : null, barang: null };
  }
  if (a === 'daftar') return { mode: 'daftar', lantai: 'all', kamar: null, barang: null };
  if (a === 'lantai' && /^\d$/.test(b) && b >= 1 && b <= state.kos.lantai) return { mode: '3d', lantai: Number(b) - 1, kamar: null, barang: null };
  const k = a === 'kamar' && kamar(b);
  if (k) return { mode: '3d', lantai: k.lantai, kamar: b, barang: L.tipeKamar(k, state).barang.includes(c) ? c : null };
  return { mode: '3d', lantai: 'all', kamar: null, barang: null };
}
const kamar = (id) => state.kamar.find((r) => r.id === id);
const tuju = (h) => { if (location.hash === h) render(); else location.hash = h; };

const tanda = (s) => `<span class="tanda ${s}">${ikon(s)}${L.STATUS[s]}</span>`;

// ---------- 3D ----------
let scene = null;
try {
  scene = buatScene($('#stage'), {
    onKamar: (id) => tuju(`#/${rute().mode === 'atur' ? 'atur/' : ''}kamar/${id}`),
    onBarang: (b) => tuju(`#/kamar/${rute().kamar}/${b}`),
  });
} catch (e) {
  console.warn('WebGL tidak tersedia', e);
  document.body.classList.add('tanpa3d');
}

function buatLabel({ jenis, data, barang, aktif, redup }) {
  const el = document.createElement('button');
  el.type = 'button';
  if (jenis === 'kamar') {
    el.className = `lbl kamar ${data.status}${redup ? ' redup' : ''}`;
    el.innerHTML = `${ikon(data.status)}<b>${esc(data.nomor)}</b>${data.rusak.length ? `<i title="Ada keluhan">${ikon('rusak')}</i>` : ''}`;
    el.setAttribute('aria-label', `Kamar ${data.nomor}, ${L.STATUS[data.status]}${data.rusak.length ? ', ada keluhan' : ''}`);
    el.onclick = () => tuju(`#/${rute().mode === 'atur' ? 'atur/' : ''}kamar/${data.id}`);
  } else {
    const rusak = data.rusak.includes(barang);
    el.className = `lbl barang${aktif ? ' aktif' : ''}${rusak ? ' rusak' : ''}`;
    el.innerHTML = `${rusak ? ikon('rusak') : ''}${ITEMS[barang].nama}`;
    el.setAttribute('aria-pressed', aktif);
    el.onclick = () => tuju(`#/kamar/${data.id}/${barang}`);
  }
  return el;
}

// ---------- Panel ----------
const hutang = (r, t) => L.tunggakan(r, t, state.aturan);

function panelRingkasan(t) {
  const s = L.ringkasan(state, t);
  const perlu = [
    ...state.kamar.filter((r) => L.statusKamar(r, t) === 'menunggak').sort((a, b) => hutang(b, t) - hutang(a, t))
      .map((r) => ({ h: `#/kamar/${r.id}`, s: 'menunggak', a: `${r.nomor} ${r.penghuni.nama}`, b: `Menunggak ${L.rupiah(hutang(r, t))}` })),
    ...state.kamar.flatMap((r) => L.keluhanAktif(r).map((k) => ({ h: `#/kamar/${r.id}/${k.barang}`, s: 'rusak', a: `${r.nomor} ${ITEMS[k.barang].nama}`, b: k.isi }))),
    ...state.kamar.filter((r) => L.statusKamar(r, t) === 'segera').map((r) => {
      const n = L.daysBetween(t, L.perluDitagih(r, t)[0].jatuhTempo);
      return { h: `#/kamar/${r.id}`, s: 'segera', a: `${r.nomor} ${r.penghuni.nama}`, b: n ? `Jatuh tempo ${n} hari lagi` : 'Jatuh tempo hari ini' };
    }),
    ...state.kamar.filter((r) => r.penghuni?.kontrakSelesai && L.daysBetween(t, r.penghuni.kontrakSelesai) <= 30).map((r) => ({
      h: `#/kamar/${r.id}`, s: 'segera', a: `${r.nomor} ${r.penghuni.nama}`, b: `Kontrak selesai ${L.tanggal(r.penghuni.kontrakSelesai)}`,
    })),
  ];
  return `
    <h1>Perlu perhatian</h1>
    ${perlu.length ? `<ul class="perlu">${perlu.map((p) => `<li><a href="${p.h}"><span class="bulat ${p.s}">${ikon(p.s)}</span><span><b>${esc(p.a)}</b><small>${esc(p.b)}</small></span></a></li>`).join('')}</ul>` : '<p class="redam">Tidak ada yang perlu ditangani hari ini.</p>'}
    <h2>30 hari terakhir</h2>
    <dl>
      ${baris('Uang masuk', L.rupiah(s.masuk))}
      ${baris('Uang keluar', L.rupiah(s.keluar))}
      ${baris(s.laba < 0 ? 'Rugi' : 'Laba', L.rupiah(Math.abs(s.laba)), 'total')}
      ${baris('Kamar terisi', `${s.terisi} dari ${s.total}`)}
    </dl>
    ${aktif === 'contoh' ? `<p class="redam">Ini data contoh. <a href="#/atur">${baca('sendiri') ? 'Buka' : 'Buat'} kos saya</a></p>` : ''}`;
}

function panelKamar(r, t) {
  const st = L.statusKamar(r, t);
  const atas = `<div class="judul"><h1>Kamar ${esc(r.nomor)}</h1>${tanda(st)}</div>`;
  const ubah = `<a class="tombol penuh" href="#/atur/kamar/${r.id}">${r.penghuni ? 'Ubah kamar dan penghuni' : 'Isi penghuni atau ubah kamar'}</a>`;
  if (!r.penghuni) return atas + panelSimulasi(r) + ubah;
  const buka = L.belumDibayar(r);
  const lama = r.tagihan.filter((x) => x.dibayar).sort((a, b) => b.dibayar.localeCompare(a.dibayar)).slice(0, 4);
  const kel = L.keluhanAktif(r);
  return `${atas}
    <dl>
      ${baris('Penghuni', esc(r.penghuni.nama))}
      ${baris('Sewa per bulan', L.rupiah(L.hargaKamar(r, state)))}
      ${baris('Masuk', L.tanggal(r.penghuni.masuk))}
      ${baris('Kontrak selesai', r.penghuni.kontrakSelesai ? L.tanggal(r.penghuni.kontrakSelesai) : 'Tanpa batas')}
    </dl>
    ${buka.map((x) => `
      <section class="tagihan">
        <h2>Tagihan ${L.tanggal(x.jatuhTempo)}</h2>
        <dl>${baris('Sewa', L.rupiah(x.jumlah))}${L.denda(x, t, state.aturan) ? baris('Denda telat', L.rupiah(L.denda(x, t, state.aturan))) : ''}${baris('Total', L.rupiah(L.totalTagihan(x, t, state.aturan)), 'total')}</dl>
        <button class="${x.jatuhTempo < t || L.daysBetween(t, x.jatuhTempo) <= L.SEGERA_HARI ? 'utama' : ''}" data-aksi="lunas" data-id="${x.id}">Tandai lunas</button>
      </section>`).join('')}
    ${kel.length ? `<h2>Keluhan</h2><ul class="perlu">${kel.map((k) => `<li><a href="#/kamar/${r.id}/${k.barang}"><span class="bulat rusak">${ikon('rusak')}</span><span><b>${ITEMS[k.barang].nama}</b><small>${esc(k.isi)}</small></span></a></li>`).join('')}</ul>` : ''}
    ${lama.length ? `<h2>Sudah dibayar</h2><dl>${lama.map((x) => baris(`${L.tanggal(x.dibayar)}<small>Tagihan ${L.tanggal(x.jatuhTempo)}. <button class="tautan" data-aksi="batal" data-id="${x.id}">Batalkan</button></small>`, L.rupiah(L.totalTagihan(x, t, state.aturan)))).join('')}</dl>` : ''}
    <p class="redam">Klik barang di kamar untuk melihat riwayat servis atau melaporkan kerusakan.</p>
    ${ubah}`;
}

const simKamar = (r) => (sim[r.id] ??= { layout: 'satu', harga: L.hargaKamar(r, state), bulan: 10 });
const tataKamar = (r, layout = 'satu') => {
  const t = L.tipeKamar(r, state);
  return M.tata(t.lebar, t.panjang, M.susunan(t.barang, layout));
};
function hasilSim(r) {
  const s = simKamar(r);
  const modal = LAYOUTS[s.layout].modal;
  const h = L.simulasiSewa(s.harga, s.bulan, modal);
  return baris('Pendapatan setahun', L.rupiah(h.tahunan)) + baris('Modal perabot', L.rupiah(modal)) + baris('Sisa setelah modal', L.rupiah(h.bersih), 'total');
}
function panelSimulasi(r) {
  const s = simKamar(r), h = L.hargaKamar(r, state);
  const pas = (k) => k === 'satu' || !tataKamar(r, k).tidakMuat.length;
  return `
    <p>Coba susunan kamar dan harga sebelum ditawarkan.</p>
    <fieldset class="pilihan"><legend>Susunan perabot</legend>
      ${Object.entries(LAYOUTS).map(([k, l]) => `<label><input type="radio" name="layout" value="${k}" ${k === s.layout ? 'checked' : ''} ${pas(k) ? '' : 'disabled'}><span>${l.nama}${pas(k) ? '' : ' (tidak muat)'}</span></label>`).join('')}
    </fieldset>
    <label class="geser">Harga sewa per bulan <output id="o-harga">${L.rupiah(s.harga)}</output>
      <input type="range" name="harga" min="${Math.floor(h * 0.6 / 50000) * 50000}" max="${Math.ceil((h * 1.6 + 400000) / 50000) * 50000}" step="50000" value="${s.harga}"></label>
    <label class="geser">Terisi dalam setahun <output id="o-bulan">${s.bulan} bulan</output>
      <input type="range" name="bulan" min="1" max="12" value="${s.bulan}"></label>
    <dl id="hasil-sim">${hasilSim(r)}</dl>
    <p class="redam">Modal dan kenaikan harga adalah asumsi contoh, bukan harga pasar.</p>`;
}

function panelBarang(r, key, t) {
  const b = r.barang[key], item = { ...ITEMS[key], ganti: state.hargaBaru[key] };
  const { kali, biaya } = L.biayaServis(b, t);
  const umur = b.dipasang && L.daysBetween(b.dipasang, t) / 365;
  const kel = L.keluhanAktif(r).filter((k) => k.barang === key);
  return `
    <a class="kembali" href="#/kamar/${r.id}">${ikon('kembali')}Kamar ${esc(r.nomor)}</a>
    <h1>${item.nama}</h1>
    ${L.saranGanti(b, item.ganti, t) ? `<p class="saran"><b>Pertimbangkan untuk diganti.</b> Biaya servis setahun ini sudah ${Math.round((biaya / item.ganti) * 100)}% dari perkiraan harga baru.</p>` : ''}
    <dl>
      ${baris('Umur', umur === null ? 'Belum diisi' : umur < 1 ? `${Math.max(1, Math.round(umur * 12))} bulan` : `${umur.toLocaleString('id-ID', { maximumFractionDigits: 1 })} tahun`)}
      ${baris('Servis setahun ini', kali ? `${kali} kali, ${L.rupiah(biaya)}` : 'Belum pernah')}
      ${baris('Perkiraan harga baru', L.rupiah(item.ganti))}
    </dl>
    ${kel.map((k) => `
      <section class="keluhan">
        <h2>${k.status === 'baru' ? 'Keluhan baru' : 'Sedang dikerjakan'}</h2>
        <p>${esc(k.isi)}<small>Dilaporkan ${L.tanggal(k.tanggal)}</small></p>
        ${k.status === 'baru'
          ? `<button class="utama" data-aksi="kerjakan" data-id="${k.id}">Mulai kerjakan</button>`
          : `<form data-form="selesai" data-id="${k.id}"><label>Biaya perbaikan (Rp)<input name="biaya" type="number" inputmode="numeric" min="0" max="100000000" step="1" required></label><button class="utama">Tandai selesai</button></form>`}
      </section>`).join('')}
    ${kel.length ? '' : `<form data-form="lapor"><label>Lapor kerusakan<textarea name="isi" rows="2" maxlength="300" required placeholder="Contoh: bunyi keras saat dinyalakan"></textarea></label><button>Kirim laporan</button></form>`}
    <h2>Riwayat servis</h2>
    ${b.servis.length ? `<dl>${[...b.servis].sort((x, y) => y.tanggal.localeCompare(x.tanggal)).map((s) => baris(`${esc(s.catatan)}<small>${L.tanggal(s.tanggal)}</small>`, L.rupiah(s.biaya))).join('')}</dl>` : '<p class="redam">Belum ada servis tercatat.</p>'}
    <details><summary>Lengkapi data barang</summary>
      <form data-form="pasang"><label>Tanggal pasang<input name="pasang" type="date" required max="${t}" value="${b.dipasang ?? ''}"></label><button>Simpan tanggal</button></form>
      <form data-form="servis"><label>Servis yang sudah lewat<input name="catatan" required maxlength="200" placeholder="Contoh: cuci AC" autocomplete="off"></label>
        <label>Tanggal servis<input name="tanggal" type="date" required max="${t}" value="${t}"></label>
        <label>Biaya (Rp)<input name="biaya" type="number" inputmode="numeric" required min="0" max="100000000" step="1"></label><button>Tambah servis</button></form>
    </details>`;
}

function tabel(t) {
  const pilihan = [['semua', 'Semua'], ...Object.entries(L.STATUS)];
  const urut = [...state.kamar].sort((a, b) => a.lantai - b.lantai);
  const rows = urut.filter((r) => filter === 'semua' || L.statusKamar(r, t) === filter);
  return `
    <div class="saring" role="group" aria-label="Saring status">${pilihan.map(([k, n]) => {
      const j = k === 'semua' ? state.kamar.length : state.kamar.filter((r) => L.statusKamar(r, t) === k).length;
      return `<button data-aksi="filter" data-id="${k}" aria-pressed="${filter === k}">${n} <span>${j}</span></button>`;
    }).join('')}</div>
    ${rows.length ? `<table><thead><tr><th>Kamar</th><th>Penghuni</th><th>Status</th><th class="lebar">Jatuh tempo</th><th class="angka">Tagihan</th></tr></thead><tbody>
    ${rows.map((r) => {
      const b = L.perluDitagih(r, t);
      return `<tr><td><a href="#/kamar/${r.id}">${esc(r.nomor)}</a></td><td>${r.penghuni ? esc(r.penghuni.nama) : '<span class="redam">Kosong</span>'}</td>
        <td>${tanda(L.statusKamar(r, t))}</td><td class="lebar">${b[0] ? L.tanggal(b[0].jatuhTempo) : ''}</td>
        <td class="angka">${b.length ? L.rupiah(b.reduce((s, x) => s + L.totalTagihan(x, t, state.aturan), 0)) : ''}</td></tr>`;
    }).join('')}</tbody></table>` : '<p class="redam">Tidak ada kamar dengan status ini.</p>'}`;
}

// ---------- Render ----------
function render() {
  const t = hariIni(), r = rute();
  const k = r.kamar && kamar(r.kamar);
  const fokus = document.activeElement?.id;
  document.title = `${state.kos.nama}: kelola kos dalam 3D`;
  $('.nama').innerHTML = `<b>${esc(state.kos.nama)}</b>${aktif === 'contoh' ? '<span>Data contoh</span>' : ''}`;
  document.body.dataset.mode = r.mode;
  document.querySelectorAll('[data-nav]').forEach((a) => (a.dataset.nav === r.mode ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current')));
  $('#stage').hidden = r.mode === 'daftar' || !scene;
  $('#panel').hidden = r.mode === 'daftar';
  $('#chat').hidden = r.mode === 'atur';
  $('#daftar').hidden = r.mode !== 'daftar';
  $('#daftar').innerHTML = r.mode === 'daftar' ? tabel(t) : '';
  $('#panel').innerHTML = (scene ? '' : '<p class="saran">Browser ini tidak mendukung 3D. Semua data tetap bisa dibuka lewat menu Daftar.</p>')
    + (r.mode === 'atur'
      ? (r.tab === 'baru' ? panelBaru() : k ? panelAturKamar(state, k, t) : panelAtur(state, r.tab, { contoh: aktif === 'contoh', adaSendiri: !!baca('sendiri') }))
      : k ? (r.barang ? panelBarang(k, r.barang, t) : panelKamar(k, t)) : panelRingkasan(t));
  const lantai = [['#/', 'all', '<span class="hp">Semua</span><span class="pc">Semua lantai</span>', 'Semua lantai'],
    ...Array.from({ length: state.kos.lantai }, (_, f) => [`#/lantai/${f + 1}`, f, `<span class="pc">Lantai</span> <span class="hp">Lt</span> ${f + 1}`, `Lantai ${f + 1}`])];
  $('#alat').innerHTML = r.mode === 'atur' ? '' : k
    ? `<a class="tombol" href="#/lantai/${k.lantai + 1}">${ikon('kembali')}Lantai ${k.lantai + 1}</a>`
    : `<div class="segmen" role="group" aria-label="Pilih lantai">${lantai.map(([h, v, n, l]) => `<a href="${h}" aria-label="${l}" ${v === r.lantai ? 'aria-current="true"' : ''}>${n}</a>`).join('')}</div>`;
  $('#legenda').innerHTML = k || r.mode === 'atur' ? '' : Object.entries(L.STATUS).map(([s, n]) => `<span class="${s}">${ikon(s)}${n}</span>`).join('') + `<span class="rusak">${ikon('rusak')}Keluhan</span>`;
  gambar3d();
  if (fokus && document.activeElement?.id !== fokus) document.getElementById(fokus)?.focus({ preventScroll: true });
}
function gambar3d() {
  const t = hariIni(), r = rute();
  if (!scene || r.mode === 'daftar') return;
  scene.perbarui(state.kamar.map((x) => {
    const { lebar, panjang } = L.tipeKamar(x, state);
    return {
      id: x.id, nomor: x.nomor, lantai: x.lantai, lebar, panjang, status: L.statusKamar(x, t),
      posisi: tataKamar(x, x.penghuni || r.mode === 'atur' ? 'satu' : simKamar(x).layout).posisi,
      rusak: L.keluhanAktif(x).map((q) => q.barang),
    };
  }), state.kos.lantai, { lantai: r.lantai, kamar: r.kamar ?? null, barang: r.barang }, sorot, buatLabel);
}

function renderChat() {
  const log = $('#log');
  log.hidden = !pesan.length;
  log.innerHTML = pesan.length ? '<button class="tutup" data-aksi="tutup">Tutup</button>' + pesan.map((p, i) => `
    <div class="pesan ${p.dari}"><p>${esc(p.teks)}</p>${p.aksi?.length ? `<div class="aksi">${p.aksi.map((a, j) => `<button data-aksi="chat" data-id="${i}:${j}">${esc(a.label)}</button>`).join('')}</div>` : ''}</div>`).join('') : '';
  log.scrollTop = log.scrollHeight;
  $('#contoh').innerHTML = pesan.length ? '' : CONTOH.map((c) => `<button data-tanya="${esc(c)}">${esc(c)}</button>`).join('');
}

function tanya(q) {
  const a = jawab(q, state, hariIni());
  pesan = [...pesan, { dari: 'saya', teks: q }, { dari: 'ai', teks: a.teks, aksi: a.aksi }].slice(-12);
  renderChat();
  if (a.tuju) {
    if (location.hash !== a.tuju) history.pushState(null, '', a.tuju);
    sorot = a.sorot ?? null;
    render();
  }
}

// ---------- Aksi ----------
function galat(teks, slot = 'galat') {
  const el = document.querySelector(`[data-slot="${slot}"]`);
  if (el) el.textContent = teks ?? '';
  return !!teks;
}
/** Hapus kamar kosong setelah memastikan tidak ada yang hilang tanpa persetujuan. */
function buang(rooms) {
  if (galat(rooms.map(M.halanganHapus).find(Boolean))) return false;
  const isi = rooms.filter(M.punyaRiwayat);
  if (isi.length && !confirm(`Kamar ${isi.map((r) => r.nomor).join(', ')} punya riwayat keluhan atau servis. Hapus kamarnya? Biaya servis tetap tercatat sebagai pengeluaran.`)) return false;
  rooms.forEach((r) => M.hapusKamar(state, r));
  return true;
}
$('#berkas').addEventListener('change', async (e) => {
  const f = e.target.files[0];
  e.target.value = '';
  if (!f) return;
  let s = null;
  try { s = M.migrasi(JSON.parse(await f.text())); } catch { /* bukan JSON */ }
  if (!M.sah(s)) return galat('File ini bukan cadangan kos yang valid. Data Anda tidak berubah.');
  if (baca('sendiri') && !confirm(`Ganti kos Anda yang tersimpan dengan cadangan "${s.kos.nama}"?`)) return;
  pakai('sendiri', s);
  tuju('#/');
});
const cariKeluhan = (id) => state.kamar.flatMap((r) => r.keluhan.map((k) => ({ r, k }))).find((x) => x.k.id === id);
const AKSI = {
  lunas(id) {
    const x = state.kamar.flatMap((r) => r.tagihan).find((y) => y.id === id);
    x.denda = L.denda(x, hariIni(), state.aturan);
    x.dibayar = hariIni();
    simpan();
  },
  batal(id) {
    if (!confirm('Batalkan pembayaran ini? Tagihannya kembali menjadi belum dibayar.')) return;
    const x = state.kamar.flatMap((r) => r.tagihan).find((y) => y.id === id);
    [x.dibayar, x.denda] = [null, 0];
    simpan();
  },
  kerjakan(id) { cariKeluhan(id).k.status = 'dikerjakan'; simpan(); },
  filter(id) { filter = id; render(); },
  reset() {
    if (confirm('Hapus semua perubahan pada data contoh?')) pakai('contoh', seed(hariIni()));
  },
  tambah(f) { galat(M.tambahKamar(state, Number(f))) || simpan(); },
  kurang(f) { if (buang([M.kamarLantai(state, Number(f)).at(-1)])) simpan(); },
  lantaiTambah() {
    const jumlah = M.kamarLantai(state, state.kos.lantai - 1).length;
    state.kos.lantai++;
    for (let i = 0; i < jumlah; i++) M.tambahKamar(state, state.kos.lantai - 1);
    simpan();
  },
  lantaiHapus() {
    if (!buang(M.kamarLantai(state, state.kos.lantai - 1))) return;
    state.kos.lantai--;
    simpan();
  },
  tipeTambah() {
    const { barang, lebar, panjang, harga } = state.tipe.at(-1);
    state.tipe.push({ id: uid(), nama: `Tipe ${state.tipe.length + 1}`, lebar, panjang, harga, barang: [...barang] });
    simpan();
  },
  tipeHapus(id) { state.tipe = state.tipe.filter((t) => t.id !== id); simpan(); },
  keluar(id) {
    const r = kamar(id), h = hutang(r, hariIni());
    if (!confirm(`${r.penghuni.nama} keluar dari kamar ${r.nomor}?${h ? ` Tunggakan ${L.rupiah(h)} akan dihapus.` : ''} Pembayaran yang sudah masuk tetap tercatat.`)) return;
    M.penghuniKeluar(state, r);
    simpan();
  },
  buka(slot) { pakai(slot); tuju('#/'); },
  hapusKos() {
    if (!confirm(`Hapus ${state.kos.nama} beserta semua penghuni, tagihan, dan riwayatnya? Tindakan ini tidak bisa dibatalkan. Unduh cadangan dulu bila ragu.`)) return;
    localStorage.removeItem(KUNCI.sendiri);
    pakai('contoh');
  },
  unduh() {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([JSON.stringify(state, null, 1)], { type: 'application/json' }));
    a.download = `${state.kos.nama.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'kos'}-${hariIni()}.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  },
  pulihkan() { $('#berkas').click(); },
  tutup() { pesan = []; sorot = null; renderChat(); render(); },
  chat(id) {
    const [i, j] = id.split(':').map(Number);
    const a = pesan[i].aksi[j];
    if (a.jenis === 'tuju') return tuju(a.data);
    pesan[i].aksi = null;
    if (a.jenis === 'pengeluaran') {
      state.pengeluaran.push({ id: uid(), tanggal: hariIni(), ...a.data });
      pesan.push({ dari: 'ai', teks: `Tercatat: ${a.data.catatan}, ${L.rupiah(a.data.jumlah)}.` });
      simpan();
    } else pesan.push({ dari: 'ai', teks: 'Baik, tidak saya catat.' });
    renderChat();
  },
};
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-aksi]');
  if (b) return AKSI[b.dataset.aksi](b.dataset.id);
  const c = e.target.closest('[data-tanya]');
  if (c) tanya(c.dataset.tanya);
});
document.addEventListener('submit', (e) => {
  e.preventDefault();
  const f = e.target, d = new FormData(f), r = rute();
  if (f.id === 'tanya') {
    const q = d.get('q').trim();
    if (q) { f.reset(); tanya(q); }
  } else if (f.dataset.form === 'lapor') {
    const isi = d.get('isi').trim();
    if (!isi) return;
    kamar(r.kamar).keluhan.push({ id: uid(), barang: r.barang, isi, tanggal: hariIni(), status: 'baru' });
    simpan();
  } else if (f.dataset.form === 'kosbaru') {
    const n = (k) => Number(d.get(k)), nama = d.get('nama').trim();
    if (!nama) return;
    if (baca('sendiri') && !confirm('Kos Anda yang sudah tersimpan akan diganti. Lanjutkan?')) return;
    pakai('sendiri', M.buatKos({ nama, lantai: n('lantai'), kamar: n('kamar'), lebar: n('lebar'), panjang: n('panjang'), harga: n('harga'), barang: d.getAll('barang') }));
    tuju('#/atur');
  } else if (f.dataset.form === 'penghuni') {
    const nama = d.get('nama').trim(), masuk = d.get('masuk'), tempo = d.get('tempo'), kontrak = d.get('kontrak') || null;
    if (!nama) return;
    if (L.daysBetween(tempo, hariIni()) > 730) return galat('Tagihan pertama paling lama dua tahun yang lalu.', 'penghuni');
    if (tempo < masuk) return galat('Tagihan pertama tidak boleh sebelum tanggal masuk.', 'penghuni');
    if (kontrak && kontrak <= tempo) return galat('Kontrak harus selesai setelah tagihan pertama.', 'penghuni');
    const k = kamar(r.kamar);
    k.penghuni = { nama, masuk, kontrakSelesai: kontrak, hariTagih: Number(tempo.slice(8)) };
    k.tagihan = [{ id: uid(), jatuhTempo: tempo, jumlah: L.hargaKamar(k, state), dibayar: null, denda: 0 }];
    simpan();
    tuju(`#/kamar/${k.id}`);
  } else if (f.dataset.form === 'ubahPenghuni') {
    const p = kamar(r.kamar).penghuni, nama = d.get('nama').trim();
    if (!nama) return;
    [p.nama, p.kontrakSelesai] = [nama, d.get('kontrak') || null];
    simpan();
    tuju(`#/kamar/${r.kamar}`);
  } else if (f.dataset.form === 'pasang') {
    kamar(r.kamar).barang[r.barang].dipasang = d.get('pasang');
    simpan();
  } else if (f.dataset.form === 'servis') {
    const catatan = d.get('catatan').trim();
    if (!catatan) return;
    kamar(r.kamar).barang[r.barang].servis.push({ tanggal: d.get('tanggal'), biaya: Number(d.get('biaya')), catatan });
    simpan();
  } else if (f.dataset.form === 'selesai') {
    const { r: km, k } = cariKeluhan(f.dataset.id);
    k.status = 'selesai';
    km.barang[k.barang].servis.push({ tanggal: hariIni(), biaya: Number(d.get('biaya')), catatan: `Perbaikan: ${k.isi}` });
    simpan();
  }
});
// Pesan yang muncul atau hilang menggeser tombol. Bila kolom ditinggalkan karena sebuah klik,
// tunda perubahan tampilan sampai klik itu selesai supaya tidak meleset.
let ditekan = false;
addEventListener('pointerdown', () => { ditekan = true; }, true);
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, () => { ditekan = false; }, true);
const setelahKlik = (fn) => {
  if (!ditekan) return fn();
  const jalan = () => { removeEventListener('pointerup', jalan); removeEventListener('pointercancel', jalan); setTimeout(fn); };
  addEventListener('pointerup', jalan);
  addEventListener('pointercancel', jalan);
};
// Kolom pengaturan: simpan tanpa menggambar ulang panel, supaya fokus dan klik berikutnya tidak hilang.
$('#panel').addEventListener('change', (e) => {
  if (!e.target.dataset.atur) return;
  const h = terapkan(state, e.target);
  setelahKlik(() => galat(h.galat, h.slot));
  if (!h.simpan) {
    if (e.target.type === 'checkbox') e.target.checked = !e.target.checked;
    else if (e.target.tagName === 'SELECT') e.target.value = kamar(rute().kamar).tipe;
    return;
  }
  for (const k in sim) delete sim[k];
  tulis();
  $('.nama b').textContent = state.kos.nama;
  setelahKlik(gambar3d);
});
$('#panel').addEventListener('input', (e) => {
  const r = kamar(rute().kamar);
  if (!r || rute().mode !== '3d' || r.penghuni || !['layout', 'harga', 'bulan'].includes(e.target.name)) return;
  const s = simKamar(r);
  if (e.target.name === 'layout') {
    s.layout = e.target.value;
    s.harga = L.hargaKamar(r, state) + LAYOUTS[s.layout].tambahSewa;
    render();
    $(`[name=layout][value=${s.layout}]`).focus();
    return;
  }
  s[e.target.name] = Number(e.target.value);
  $('#o-harga').textContent = L.rupiah(s.harga);
  $('#o-bulan').textContent = `${s.bulan} bulan`;
  $('#hasil-sim').innerHTML = hasilSim(r);
});
const ganti = () => { sorot = null; render(); $('#panel').scrollTop = 0; };
addEventListener('hashchange', ganti);
addEventListener('popstate', ganti);

// Data kos sendiri ada tetapi tidak terbaca: simpan salinannya, jangan sampai tertimpa.
const mentah = simpanan.get(KUNCI.sendiri);
const takTerbaca = mentah && !baca('sendiri');
renderChat();
simpan();
if (takTerbaca) {
  try { localStorage.setItem('kos3d-takterbaca', mentah); } catch { /* penuh */ }
  $('#gagal').textContent = 'Data kos Anda tidak bisa dibaca, jadi yang tampil adalah data contoh. Pulihkan dari file cadangan lewat Atur kos.';
  $('#gagal').hidden = false;
}
