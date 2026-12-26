// Semua perhitungan uang dan status ada di sini, bukan di AI.
export const SEGERA_HARI = 7;
export const STATUS = {
  lunas: 'Lunas', segera: 'Segera jatuh tempo', menunggak: 'Menunggak', kosong: 'Kosong',
};

export function isoToday(now = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${p(now.getMonth() + 1)}-${p(now.getDate())}`;
}
export const addDays = (iso, n) => new Date(Date.parse(iso) + n * 864e5).toISOString().slice(0, 10);
export const daysBetween = (a, b) => Math.round((Date.parse(b) - Date.parse(a)) / 864e5);
/** Bulan berikutnya pada tanggal tagih yang sama; 31 menjadi 28/30 bila perlu, lalu kembali ke 31. */
export function bulanDepan(iso, hari = Number(iso.slice(8))) {
  const [y, m] = iso.split('-').map(Number);
  const akhir = new Date(Date.UTC(y, m + 1, 0)).getUTCDate();
  return new Date(Date.UTC(y, m, Math.min(hari, akhir))).toISOString().slice(0, 10);
}
export const rupiah = (n) => 'Rp' + Math.round(n).toLocaleString('id-ID');
export const tanggal = (iso) =>
  new Date(iso).toLocaleDateString('id-ID', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });

export const tipeKamar = (room, state) => state.tipe.find((t) => t.id === room.tipe);
export const hargaKamar = (room, state) => room.harga ?? tipeKamar(room, state).harga;

export function denda(inv, today, aturan) {
  if (inv.dibayar) return inv.denda ?? 0;
  const telat = daysBetween(inv.jatuhTempo, today) - aturan.tenggang;
  return Math.min(Math.max(0, telat) * aturan.dendaPerHari, aturan.dendaMaks);
}
export const totalTagihan = (inv, today, aturan) => inv.jumlah + denda(inv, today, aturan);
export const belumDibayar = (room) =>
  room.tagihan.filter((t) => !t.dibayar).sort((a, b) => a.jatuhTempo.localeCompare(b.jatuhTempo));
/** Tagihan yang perlu ditagih sekarang: lewat jatuh tempo atau jatuh tempo dalam 7 hari. */
export const perluDitagih = (room, today) => belumDibayar(room).filter((t) => daysBetween(today, t.jatuhTempo) <= SEGERA_HARI);

export function statusKamar(room, today) {
  if (!room.penghuni) return 'kosong';
  const tagih = perluDitagih(room, today);
  if (tagih.some((t) => t.jatuhTempo < today)) return 'menunggak';
  return tagih.length ? 'segera' : 'lunas';
}

/** Total yang sudah lewat jatuh tempo, termasuk denda. */
export const tunggakan = (room, today, aturan) =>
  belumDibayar(room).filter((t) => t.jatuhTempo < today).reduce((s, t) => s + totalTagihan(t, today, aturan), 0);

/** Lengkapi tagihan bulanan sampai ada satu yang jatuh tempo hari ini atau sesudahnya dan belum dibayar. */
export function lengkapiTagihan(room, state, today, idBaru) {
  if (!room.penghuni || !room.tagihan.length) return false;
  let berubah = false;
  for (let i = 0; i < 60; i++) {
    const akhir = room.tagihan.reduce((a, b) => (b.jatuhTempo > a.jatuhTempo ? b : a));
    if (!akhir.dibayar && akhir.jatuhTempo >= today) break;
    const berikut = bulanDepan(akhir.jatuhTempo, room.penghuni.hariTagih);
    if (room.penghuni.kontrakSelesai && berikut >= room.penghuni.kontrakSelesai) break;
    room.tagihan.push({ id: idBaru(), jatuhTempo: berikut, jumlah: hargaKamar(room, state), dibayar: null, denda: 0 });
    berubah = true;
  }
  return berubah;
}

export const keluhanAktif = (room) => room.keluhan.filter((k) => k.status !== 'selesai');

export function biayaServis(barang, today, hari = 365) {
  const s = barang.servis.filter((x) => daysBetween(x.tanggal, today) <= hari);
  return { kali: s.length, biaya: s.reduce((a, x) => a + x.biaya, 0) };
}

/** Saran ganti jika servis setahun >= 3 kali dan biayanya > 35% harga barang baru. */
export function saranGanti(barang, hargaBaru, today) {
  const { kali, biaya } = biayaServis(barang, today);
  return kali >= 3 && biaya > hargaBaru * 0.35;
}

export function palingBoros(state, today) {
  let best = null;
  for (const room of state.kamar) {
    for (const key of tipeKamar(room, state).barang) {
      const s = biayaServis(room.barang[key], today);
      if (s.biaya > 0 && (!best || s.biaya > best.biaya)) best = { room, key, ...s };
    }
  }
  return best;
}

export function ringkasan(state, today) {
  const baru = (iso) => iso && iso <= today && daysBetween(iso, today) < 30;
  const servis = state.kamar.flatMap((r) => Object.values(r.barang).flatMap((b) => b.servis));
  const masuk = [...state.arsip, ...state.kamar.flatMap((r) => r.tagihan)].filter((t) => baru(t.dibayar))
    .reduce((s, t) => s + totalTagihan(t, today, state.aturan), 0);
  const keluar = state.pengeluaran.filter((p) => baru(p.tanggal)).reduce((s, p) => s + p.jumlah, 0)
    + servis.filter((x) => baru(x.tanggal)).reduce((s, x) => s + x.biaya, 0);
  return {
    total: state.kamar.length,
    terisi: state.kamar.filter((r) => r.penghuni).length,
    tunggakan: state.kamar.reduce((s, r) => s + tunggakan(r, today, state.aturan), 0),
    masuk, keluar, laba: masuk - keluar,
  };
}

export function simulasiSewa(harga, bulanTerisi, modal) {
  const tahunan = harga * bulanTerisi;
  return { tahunan, bersih: tahunan - modal };
}
