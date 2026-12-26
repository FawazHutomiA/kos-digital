// AI SIMULASI: pencocokan kata kunci, bukan model bahasa.
// Bentuk jawabannya { teks, tuju, sorot, aksi } sengaja dibuat sama dengan yang nanti
// dihasilkan model sungguhan lewat pemanggilan fungsi, jadi UI tidak perlu berubah.
import { ITEMS } from './data.js';
import {
  statusKamar, tunggakan, keluhanAktif, palingBoros, ringkasan, saranGanti, belumDibayar,
  totalTagihan, daysBetween, rupiah, tanggal, STATUS, hargaKamar,
} from './logic.js';

export const CONTOH = [
  'Siapa yang menunggak?',
  'Kamar mana paling boros perawatan?',
  'Bagaimana keuangan 30 hari terakhir?',
  'Catat beli sapu 45rb',
];

export function bacaNominal(teks) {
  const bersih = teks.replace(/kamar\s*[a-z-]*\d+[a-z]?(?![\w.])/gi, ' ');
  const re = /(\d+(?:[.,]\d+)*)\s*(ribu|rb|k|juta|jt)?(?![a-z\d])/gi;
  for (const m of bersih.matchAll(re)) {
    const unit = m[2]?.toLowerCase();
    const ribuan = /^\d{1,3}([.,]\d{3})+$/.test(m[1]);
    let n = ribuan ? Number(m[1].replace(/[.,]/g, '')) : Number(m[1].replace(',', '.'));
    if (unit) n *= /^(juta|jt)$/.test(unit) ? 1e6 : 1e3;
    if (Number.isFinite(n) && n >= 1000) return { jumlah: Math.round(n), potongan: m[0] };
  }
  return null;
}

const daftar = (rooms) => rooms.map((r) => r.nomor).join(', ');

export function jawab(pertanyaan, state, today) {
  const q = pertanyaan.toLowerCase();
  const ada = (re) => re.test(q);
  const nominal = bacaNominal(q);
  // Nomor kamar bebas ("101", "A1"): cocokkan kata utuh, tetapi "kamar kosong" bukan nomor.
  const kata = q.split(/[^a-z0-9-]+/);
  const sebut = q.match(/kamar\s+([a-z0-9-]+)/)?.[1];
  const kamar = state.kamar.find((r) => r.nomor.toLowerCase() === sebut)
    ?? state.kamar.find((r) => /\d/.test(r.nomor) && r.nomor.length > 1 && kata.includes(r.nomor.toLowerCase()));
  const nomor = kamar?.nomor ?? (/\d/.test(sebut ?? '') ? sebut : null);
  const hutang = (r) => tunggakan(r, today, state.aturan);

  if (nominal && ada(/\b(catat|beli|bayar|pengeluaran|keluar)\b/)) {
    if (nomor && ada(/\bbayar\b/)) {
      return {
        teks: 'Pembayaran sewa tidak saya catat dari chat, supaya status lunas tidak salah. Tandai lewat tagihan di kamarnya.',
        tuju: kamar ? `#/kamar/${kamar.id}` : null,
      };
    }
    const catatan = pertanyaan.replace(new RegExp(nominal.potongan.trim().replace(/[.]/g, '\\.'), 'i'), '')
      .replace(/^\s*(tolong\s+)?(catat|pengeluaran)\s*/i, '').replace(/\brp\.?\s*/i, '').replace(/\s+/g, ' ').trim() || 'Pengeluaran';
    return {
      teks: `Catat pengeluaran ini? "${catatan}" sebesar ${rupiah(nominal.jumlah)}, tanggal ${tanggal(today)}.`,
      aksi: [{ label: 'Ya, catat', jenis: 'pengeluaran', data: { jumlah: nominal.jumlah, catatan } }, { label: 'Batal', jenis: 'batal' }],
    };
  }

  if (nomor && !kamar) return { teks: `Kamar ${nomor} tidak ada. Kamar yang tersedia: ${daftar(state.kamar)}.` };

  if (kamar) {
    const st = statusKamar(kamar, today);
    const kel = keluhanAktif(kamar);
    let teks = st === 'kosong'
      ? `Kamar ${kamar.nomor} kosong, sewanya ${rupiah(hargaKamar(kamar, state))} per bulan.`
      : `Kamar ${kamar.nomor} dihuni ${kamar.penghuni.nama}. Status: ${STATUS[st].toLowerCase()}.`;
    if (st === 'menunggak') teks += ` Total yang harus dibayar ${rupiah(hutang(kamar))}.`;
    if (kel.length) teks += ` Ada keluhan: ${kel.map((k) => ITEMS[k.barang].nama).join(', ')}.`;
    return { teks, tuju: `#/kamar/${kamar.id}` };
  }

  if (ada(/tunggak|nunggak|belum\s+(bayar|lunas)|telat/)) {
    const r = state.kamar.filter((x) => statusKamar(x, today) === 'menunggak').sort((a, b) => hutang(b) - hutang(a));
    if (!r.length) return { teks: 'Tidak ada yang menunggak hari ini.', tuju: '#/' };
    return {
      teks: `${r.length} kamar menunggak, total ${rupiah(r.reduce((s, x) => s + hutang(x), 0))}. `
        + r.map((x) => `${x.penghuni.nama} (${x.nomor}) ${rupiah(hutang(x))}`).join('; ') + '.',
      tuju: '#/', sorot: r.map((x) => x.id),
      aksi: r.map((x) => ({ label: `Buka ${x.nomor}`, jenis: 'tuju', data: `#/kamar/${x.id}` })),
    };
  }

  if (ada(/jatuh\s*tempo|minggu ini|segera/)) {
    const r = state.kamar.filter((x) => statusKamar(x, today) === 'segera');
    if (!r.length) return { teks: 'Tidak ada tagihan yang jatuh tempo dalam 7 hari.', tuju: '#/' };
    return {
      teks: r.map((x) => {
        const t = belumDibayar(x)[0];
        const n = daysBetween(today, t.jatuhTempo);
        return `${x.penghuni.nama} (${x.nomor}) ${rupiah(totalTagihan(t, today, state.aturan))}, ${n === 0 ? 'hari ini' : `${n} hari lagi`}`;
      }).join('; ') + '.',
      tuju: '#/', sorot: r.map((x) => x.id),
    };
  }

  if (ada(/boros|servis|perawatan|sering rusak/)) {
    const b = palingBoros(state, today);
    if (!b) return { teks: 'Belum ada biaya servis dalam setahun terakhir.' };
    const item = { ...ITEMS[b.key], ganti: state.hargaBaru[b.key] };
    const ganti = saranGanti(b.room.barang[b.key], item.ganti, today);
    return {
      teks: `${item.nama} di kamar ${b.room.nomor}: ${b.kali} kali servis setahun ini, total ${rupiah(b.biaya)}. `
        + (ganti ? `Itu ${Math.round((b.biaya / item.ganti) * 100)}% dari perkiraan harga baru (${rupiah(item.ganti)}), jadi pertimbangkan untuk diganti.` : 'Masih wajar, belum perlu diganti.'),
      tuju: `#/kamar/${b.room.id}/${b.key}`,
    };
  }

  if (ada(/kosong|tersedia/)) {
    const r = state.kamar.filter((x) => !x.penghuni);
    if (!r.length) return { teks: 'Semua kamar terisi.', tuju: '#/' };
    return {
      teks: `${r.length} kamar kosong: ${daftar(r)}. Potensi sewanya ${rupiah(r.reduce((s, x) => s + hargaKamar(x, state), 0))} per bulan.`,
      tuju: '#/', sorot: r.map((x) => x.id),
      aksi: r.map((x) => ({ label: `Simulasi ${x.nomor}`, jenis: 'tuju', data: `#/kamar/${x.id}` })),
    };
  }

  if (ada(/keluhan|rusak|bocor|perbaikan/)) {
    const r = state.kamar.filter((x) => keluhanAktif(x).length);
    if (!r.length) return { teks: 'Tidak ada keluhan yang terbuka.', tuju: '#/' };
    return {
      teks: r.flatMap((x) => keluhanAktif(x).map((k) => `${x.nomor}, ${ITEMS[k.barang].nama}: ${k.isi}`)).join(' '),
      tuju: '#/', sorot: r.map((x) => x.id),
      aksi: r.map((x) => ({ label: `Buka ${x.nomor}`, jenis: 'tuju', data: `#/kamar/${x.id}/${keluhanAktif(x)[0].barang}` })),
    };
  }

  if (ada(/keuangan|laba|untung|rugi|pendapatan|pemasukan|pengeluaran|laporan|ringkas/)) {
    const s = ringkasan(state, today);
    return {
      teks: `30 hari terakhir: masuk ${rupiah(s.masuk)}, keluar ${rupiah(s.keluar)}, ${s.laba < 0 ? 'rugi' : 'laba'} ${rupiah(Math.abs(s.laba))}. `
        + `Masih ada tunggakan ${rupiah(s.tunggakan)} dan ${s.total - s.terisi} kamar kosong.`,
      tuju: '#/',
    };
  }

  return { teks: 'Saya masih simulasi, jadi baru paham soal tunggakan, jatuh tempo, kamar kosong, keluhan, perawatan, keuangan, nomor kamar, dan mencatat pengeluaran.' };
}
