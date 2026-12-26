// Panel "Atur kos". Kolom ber-data-atur langsung tersimpan saat diubah; form disimpan lewat tombol.
import { ITEMS } from './data.js';
import { BATAS, NOMOR, tata, kamarLantai, keluhanTerhalang, samakanBarang } from './model.js';
import { hargaKamar, tipeKamar, rupiah, tanggal } from './logic.js';
import { esc, ikon } from './util.js';

const TAB = [['', 'Bangunan'], ['tipe', 'Tipe kamar'], ['kamar', 'Kamar'], ['aturan', 'Aturan']];
const angka = (id, label, nilai, attr = '', satuan = '') =>
  `<label for="${id}">${label}<span class="isian"><input id="${id}" type="number" inputmode="decimal" data-atur="${id}" value="${nilai ?? ''}" ${attr}>${satuan ? `<i>${satuan}</i>` : ''}</span></label>`;
const teks = (id, label, nilai, maks) => `<label for="${id}">${label}<input id="${id}" data-atur="${id}" value="${esc(nilai)}" maxlength="${maks}" autocomplete="off"></label>`;
const ukuran = (min, max) => `min="${min}" max="${max}" step="0.1" required`;
const UANG = 'min="0" max="1000000000" step="1"';
const cekBarang = (awalan, dipilih, atur) => `<fieldset class="cek"><legend>Isi kamar</legend>${Object.entries(ITEMS).map(([k, i]) =>
  `<label><input type="checkbox" ${atur ? `id="${awalan}:${k}" data-atur="${awalan}:${k}"` : `name="barang" value="${k}"`} ${dipilih.includes(k) ? 'checked' : ''}><span>${i.nama}</span></label>`).join('')}</fieldset>`;

export function pesanMuat(t) {
  const { tidakMuat } = tata(t.lebar, t.panjang, t.barang);
  return tidakMuat.length ? `Tidak muat di ukuran ini: ${tidakMuat.map((k) => ITEMS[k].nama.toLowerCase()).join(', ')}.` : '';
}

export function panelBaru() {
  return `
    <a class="kembali" href="#/atur">${ikon('kembali')}Atur kos</a>
    <h1>Buat kos saya</h1>
    <p class="redam">Isi gambaran umumnya dulu. Tiap lantai, tipe, dan kamar bisa diubah setelah ini.</p>
    <form data-form="kosbaru">
      <label>Nama kos<input name="nama" required maxlength="60" autocomplete="off"></label>
      <div class="dua">
        <label>Jumlah lantai<input name="lantai" type="number" required min="1" max="${BATAS.lantai}" value="2"></label>
        <label>Kamar per lantai<input name="kamar" type="number" required min="1" max="${BATAS.kamar}" value="5"></label>
        <label>Lebar kamar (m)<input name="lebar" type="number" ${ukuran(...BATAS.lebar)} value="3"></label>
        <label>Panjang kamar (m)<input name="panjang" type="number" ${ukuran(...BATAS.panjang)} value="4"></label>
      </div>
      <label>Sewa per bulan (Rp)<input name="harga" type="number" required ${UANG}></label>
      ${cekBarang('', ['kasur', 'lemari', 'meja', 'mandi', 'lampu'], false)}
      <button class="utama">Buat bangunan</button>
    </form>`;
}

function tabBangunan(state, info) {
  return `
    ${info.contoh ? `<div class="saran"><b>Ini data contoh.</b> ${info.adaSendiri ? 'Kos Anda tersimpan terpisah.' : 'Buat kos Anda sendiri, terpisah dari contoh ini.'}
      ${info.adaSendiri ? '<button class="utama" data-aksi="buka" data-id="sendiri">Buka kos saya</button>' : '<a class="tombol utama" href="#/atur/baru">Buat kos saya</a>'}</div>` : ''}
    ${teks('nama', 'Nama kos', state.kos.nama, 60)}
    <h2>Lantai dan jumlah kamar</h2>
    ${Array.from({ length: state.kos.lantai }, (_, f) => {
      const n = kamarLantai(state, f).length;
      return `<div class="langkah"><span>Lantai ${f + 1}</span>
        <button id="kurang${f}" data-aksi="kurang" data-id="${f}" aria-label="Kurangi kamar lantai ${f + 1}" ${n <= 1 ? 'disabled' : ''}>−</button>
        <output>${n} kamar</output>
        <button id="tambah${f}" data-aksi="tambah" data-id="${f}" aria-label="Tambah kamar lantai ${f + 1}" ${n >= BATAS.kamar ? 'disabled' : ''}>+</button></div>`;
    }).join('')}
    <div class="aksi">
      <button id="lt-tambah" data-aksi="lantaiTambah" ${state.kos.lantai >= BATAS.lantai ? 'disabled' : ''}>Tambah lantai</button>
      <button id="lt-hapus" data-aksi="lantaiHapus" ${state.kos.lantai <= 1 ? 'disabled' : ''}>Hapus lantai ${state.kos.lantai}</button>
    </div>
    <p class="galat" data-slot="galat" role="alert"></p>
    <h2>Data</h2>
    ${info.contoh ? '<p class="redam">Perubahan pada data contoh tidak memengaruhi kos Anda.</p>'
      : '<p class="redam">Data hanya ada di browser ini. Unduh cadangan secara berkala.</p>'}
    <div class="aksi">
      ${info.contoh ? '<button data-aksi="reset">Kembalikan data contoh</button>'
        : '<button data-aksi="unduh">Unduh cadangan</button><button data-aksi="buka" data-id="contoh">Lihat data contoh</button>'}
      <button data-aksi="pulihkan">Pulihkan cadangan</button>
      ${info.contoh ? '' : '<button class="bahaya" data-aksi="hapusKos">Hapus kos saya</button>'}
    </div>`;
}

function tabTipe(state) {
  return `${state.tipe.map((t) => {
    const n = state.kamar.filter((r) => r.tipe === t.id).length;
    const a = `tipe:${t.id}`;
    return `<section class="tipe">
      ${teks(`${a}:nama`, 'Nama tipe', t.nama, 30)}
      <div class="dua">${angka(`${a}:lebar`, 'Lebar', t.lebar, ukuran(...BATAS.lebar), 'm')}${angka(`${a}:panjang`, 'Panjang', t.panjang, ukuran(...BATAS.panjang), 'm')}</div>
      ${angka(`${a}:harga`, 'Sewa per bulan (Rp)', t.harga, `${UANG} required`)}
      ${cekBarang(`${a}:barang`, t.barang, true)}
      <p class="galat" data-slot="${t.id}" role="alert">${pesanMuat(t)}</p>
      <div class="kaki"><span class="redam">${n ? `Dipakai ${n} kamar` : 'Belum dipakai'}</span>${n || state.tipe.length < 2 ? '' : `<button data-aksi="tipeHapus" data-id="${t.id}">Hapus tipe</button>`}</div>
    </section>`;
  }).join('')}
  <button data-aksi="tipeTambah" id="tipe-tambah" ${state.tipe.length >= BATAS.tipe ? 'disabled' : ''}>Tambah tipe kamar</button>
  <p class="redam">Harga baru berlaku untuk tagihan yang dibuat setelah ini.</p>`;
}

function tabKamar(state) {
  return Array.from({ length: state.kos.lantai }, (_, f) => `<h2>Lantai ${f + 1}</h2><ul class="perlu">${kamarLantai(state, f).map((r) =>
    `<li><a href="#/atur/kamar/${r.id}"><span><b>${esc(r.nomor)}</b><small>${esc(tipeKamar(r, state).nama)}, ${rupiah(hargaKamar(r, state))}, ${r.penghuni ? esc(r.penghuni.nama) : 'kosong'}</small></span></a></li>`).join('')}</ul>`).join('');
}

function tabAturan(state) {
  return `<h2>Denda keterlambatan</h2>
    ${angka('aturan:tenggang', 'Masa tenggang', state.aturan.tenggang, 'min="0" max="60" step="1" required', 'hari')}
    ${angka('aturan:dendaPerHari', 'Denda per hari (Rp)', state.aturan.dendaPerHari, `${UANG} required`)}
    ${angka('aturan:dendaMaks', 'Denda maksimal (Rp)', state.aturan.dendaMaks, `${UANG} required`)}
    <p class="redam">Berlaku juga untuk tagihan yang belum dibayar.</p>
    <h2>Perkiraan harga barang baru</h2>
    <p class="redam">Dipakai untuk menyarankan kapan barang lebih baik diganti.</p>
    ${Object.entries(ITEMS).map(([k, i]) => angka(`baru:${k}`, `${i.nama} (Rp)`, state.hargaBaru[k], `${UANG} required`)).join('')}
    <p class="galat" data-slot="galat" role="alert"></p>`;
}

export function panelAtur(state, tab, info) {
  const isi = { '': () => tabBangunan(state, info), tipe: () => tabTipe(state), kamar: () => tabKamar(state), aturan: () => tabAturan(state) }[tab]();
  return `<h1>Atur kos</h1>
    <div class="tab" role="group" aria-label="Bagian pengaturan">${TAB.map(([k, n]) => `<a href="#/atur${k ? `/${k}` : ''}" ${k === tab ? 'aria-current="true"' : ''}>${n}</a>`).join('')}</div>
    <div class="atur">${isi}</div>`;
}

export function panelAturKamar(state, r, today) {
  const t = tipeKamar(r, state), a = `kamar:${r.id}`;
  return `
    <a class="kembali" href="#/atur/kamar">${ikon('kembali')}Semua kamar</a>
    <h1>Atur kamar ${esc(r.nomor)}</h1>
    <div class="atur">
      ${teks(`${a}:nomor`, 'Nomor kamar', r.nomor, 6)}
      <label for="${a}:tipe">Tipe kamar<select id="${a}:tipe" data-atur="${a}:tipe">${state.tipe.map((x) => `<option value="${x.id}" ${x.id === r.tipe ? 'selected' : ''}>${esc(x.nama)}</option>`).join('')}</select></label>
      ${angka(`${a}:harga`, 'Harga khusus (Rp)', r.harga, `${UANG} placeholder="Ikut tipe: ${t.harga}"`)}
      <p class="galat" data-slot="galat" role="alert"></p>
    </div>
    ${r.penghuni ? `<h2>Penghuni</h2>
      <form data-form="ubahPenghuni">
        <label>Nama<input name="nama" required maxlength="60" value="${esc(r.penghuni.nama)}"></label>
        <label>Kontrak selesai (boleh kosong)<input name="kontrak" type="date" max="2100-01-01" min="${r.penghuni.masuk}" value="${r.penghuni.kontrakSelesai ?? ''}"></label>
        <button class="utama">Simpan penghuni</button>
      </form>
      <button class="bahaya penuh" data-aksi="keluar" data-id="${r.id}">Catat penghuni keluar</button>`
      : `<h2>Isi penghuni</h2>
      <form data-form="penghuni">
        <label>Nama<input name="nama" required maxlength="60" autocomplete="off"></label>
        <label>Tanggal masuk<input name="masuk" type="date" required value="${today}" max="2100-01-01"></label>
        <label>Tagihan pertama yang belum dibayar<input name="tempo" type="date" required value="${today}" max="2100-01-01"></label>
        <label>Kontrak selesai (boleh kosong)<input name="kontrak" type="date" max="2100-01-01"></label>
        <button class="utama">Simpan penghuni</button>
        <p class="redam">Tagihan bulan berikutnya dibuat otomatis pada tanggal yang sama.</p>
        <p class="galat" data-slot="penghuni" role="alert"></p>
      </form>`}`;
}

/** Terapkan satu kolom. Mengembalikan { galat, slot } atau {}. */
export function terapkan(state, el) {
  const [jenis, a, b, c] = el.dataset.atur.split(':');
  const nilai = el.value.trim();
  const tolak = (galat, slot = 'galat') => ({ galat, slot });
  if (!el.checkValidity()) {
    const id = (n) => Number(n).toLocaleString('id-ID');
    const v = el.validity;
    const isi = v.stepMismatch && !v.rangeUnderflow && !v.rangeOverflow ? `Isi dengan kelipatan ${id(el.step)}.` : `Isi dengan angka ${id(el.min)} sampai ${id(el.max)}.`;
    return tolak(`${isi} Nilai sebelumnya masih dipakai.`, jenis === 'tipe' ? a : 'galat');
  }
  if (jenis === 'nama') {
    if (!nilai) return tolak('Nama kos tidak boleh kosong.');
    state.kos.nama = nilai;
  } else if (jenis === 'aturan') state.aturan[a] = Number(nilai);
  else if (jenis === 'baru') state.hargaBaru[a] = Number(nilai);
  else if (jenis === 'tipe') {
    const t = state.tipe.find((x) => x.id === a);
    if (b === 'nama') {
      if (!nilai) return tolak('Nama tipe tidak boleh kosong.', a);
      t.nama = nilai;
    } else if (b === 'barang') {
      const barang = el.checked ? [...t.barang, c] : t.barang.filter((k) => k !== c);
      const halang = keluhanTerhalang(state.kamar.filter((r) => r.tipe === a), barang);
      if (halang) return tolak(halang, a);
      t.barang = barang;
      samakanBarang(state);
    } else t[b] = Number(nilai);
    return { galat: pesanMuat(t), slot: a, simpan: true };
  } else if (jenis === 'kamar') {
    const r = state.kamar.find((x) => x.id === a);
    if (b === 'nomor') {
      if (!NOMOR.test(nilai)) return tolak('Nomor kamar: 1 sampai 6 huruf, angka, atau tanda hubung.');
      if (state.kamar.some((x) => x !== r && x.nomor.toLowerCase() === nilai.toLowerCase())) return tolak(`Nomor ${nilai} sudah dipakai.`);
      r.nomor = nilai;
    } else if (b === 'tipe') {
      const halang = keluhanTerhalang([r], state.tipe.find((x) => x.id === nilai).barang);
      if (halang) return tolak(halang);
      r.tipe = nilai;
      samakanBarang(state);
    } else r.harga = nilai === '' ? null : Number(nilai);
  }
  return { simpan: true };
}
