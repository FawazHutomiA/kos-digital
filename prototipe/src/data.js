// Katalog dan data contoh. Tanggal contoh relatif terhadap hari ini supaya demo tidak basi.
import { addDays } from './logic.js';

export const ITEMS = {
  ac: { nama: 'AC' }, kipas: { nama: 'Kipas angin' }, kasur: { nama: 'Kasur' }, lemari: { nama: 'Lemari' },
  meja: { nama: 'Meja belajar' }, mandi: { nama: 'Kamar mandi' }, lampu: { nama: 'Lampu' },
};
// Perkiraan awal, bisa diubah pemilik di menu Atur kos.
export const HARGA_BARU = { ac: 3500000, kipas: 350000, kasur: 1800000, lemari: 1400000, meja: 900000, mandi: 2500000, lampu: 85000 };
export const ATURAN_AWAL = { tenggang: 3, dendaPerHari: 10000, dendaMaks: 150000 };

// Asumsi simulasi untuk kamar kosong, bukan harga pasar.
export const LAYOUTS = {
  satu: { nama: 'Sesuai tipe kamar', modal: 0, tambahSewa: 0 },
  kerja: { nama: 'Meja kerja lebar', modal: 900000, tambahSewa: 100000 },
  dua: { nama: 'Dua kasur', modal: 1800000, tambahSewa: 350000 },
};

export const TIPE_CONTOH = [
  { id: 'kipas', nama: 'Kipas', lebar: 3, panjang: 4, harga: 950000, barang: ['kipas', 'kasur', 'lemari', 'meja', 'mandi', 'lampu'] },
  { id: 'ac', nama: 'AC', lebar: 3, panjang: 4, harga: 1500000, barang: ['ac', 'kasur', 'lemari', 'meja', 'mandi', 'lampu'] },
];

export function seed(today) {
  const d = (n) => addDays(today, n);
  const room = (id, tipeId, harga, nama, jatuhTempo, opsi = {}) => {
    const tipe = TIPE_CONTOH.find((t) => t.id === tipeId);
    const barang = Object.fromEntries(tipe.barang.map((k) => [k, { dipasang: d(-(opsi.umur ?? 700)), servis: [] }]));
    for (const [key, hari, biaya, catatan] of opsi.servis ?? []) barang[key].servis.push({ tanggal: d(hari), biaya, catatan });
    return {
      id, nomor: id, lantai: Number(id[0]) - 1, tipe: tipeId, harga: harga === tipe.harga ? null : harga, barang,
      penghuni: nama ? { nama, masuk: d(-240), kontrakSelesai: d(opsi.kontrak ?? 125), hariTagih: Number(d(jatuhTempo).slice(8)) } : null,
      tagihan: nama ? [
        { id: `${id}-a`, jatuhTempo: d(jatuhTempo - 30), jumlah: harga, dibayar: d(jatuhTempo - 31), denda: 0 },
        { id: `${id}-b`, jatuhTempo: d(jatuhTempo), jumlah: harga, dibayar: opsi.lunas ? d(jatuhTempo - 1) : null, denda: 0 },
      ] : [],
      keluhan: (opsi.keluhan ?? []).map(([key, isi, hari, status], i) => ({ id: `${id}-k${i}`, barang: key, isi, tanggal: d(hari), status })),
    };
  };
  return {
    versi: 2,
    kos: { nama: 'Kos Melati', lantai: 2 },
    aturan: { ...ATURAN_AWAL },
    hargaBaru: { ...HARGA_BARU },
    tipe: structuredClone(TIPE_CONTOH),
    kamar: [
      room('101', 'kipas', 950000, 'Rani Puspita', -4, { lunas: true }),
      room('102', 'kipas', 950000, 'Dimas Saputra', -12, { servis: [['kipas', -90, 75000, 'Ganti kapasitor']] }),
      room('103', 'ac', 1500000, 'Laras Wening', 3, { keluhan: [['mandi', 'Keran menetes terus walau sudah ditutup.', -1, 'baru']] }),
      room('104', 'ac', 1500000, null, 0, { umur: 400 }),
      room('105', 'ac', 1500000, 'Yoga Pratama', -9, { lunas: true, servis: [['ac', -150, 150000, 'Cuci AC']] }),
      room('201', 'kipas', 1000000, 'Sinta Maharani', -6, { lunas: true, kontrak: 21 }),
      room('202', 'ac', 1550000, 'Bagas Nugroho', 5, { servis: [['mandi', -60, 200000, 'Perbaikan saluran mampet']] }),
      room('203', 'ac', 1550000, null, 0, { umur: 300, servis: [['kasur', -20, 120000, 'Cuci kasur']] }),
      room('204', 'ac', 1550000, 'Mega Lestari', -2, {
        lunas: true, umur: 2300,
        servis: [
          ['ac', -330, 250000, 'Isi freon'], ['ac', -210, 350000, 'Tambal pipa bocor'],
          ['ac', -95, 400000, 'Ganti kapasitor dan cuci'], ['ac', -18, 650000, 'Perbaikan modul'],
        ],
        keluhan: [['ac', 'AC menetes lagi dan kurang dingin.', -2, 'dikerjakan']],
      }),
      room('205', 'kipas', 1000000, 'Fajar Hidayat', -25),
    ],
    arsip: [],
    pengeluaran: [
      { id: 'p1', tanggal: d(-15), jumlah: 1240000, catatan: 'Listrik area bersama' },
      { id: 'p2', tanggal: d(-11), jumlah: 350000, catatan: 'Internet' },
      { id: 'p3', tanggal: d(-6), jumlah: 180000, catatan: 'Alat kebersihan' },
    ],
  };
}
