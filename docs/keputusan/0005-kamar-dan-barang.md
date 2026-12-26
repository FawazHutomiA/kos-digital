# 0005: Properti, kamar, dan barang

Tanggal: 26 Desember 2026 · Status: berlaku

## Batas ukuran

| Isian             | Batas                                                          |
| ----------------- | -------------------------------------------------------------- |
| Lantai            | 1–6                                                            |
| Kamar             | 100 kamar aktif per properti, 30 per lantai di panduan awal    |
| Lebar dan panjang | 2,4–6 m dan 2,4–7 m, disimpan dalam sentimeter                 |
| Harga             | Rp0–Rp1.000.000.000 per bulan                                  |
| Nomor kamar       | 1–10 huruf, angka, atau tanda hubung, tanpa membedakan kapital |

Batas lantai dan jumlah kamar mengikuti target 3D di konsep bagian 5. Aturannya ada di `crates/domain/src/kos.rs`. Web hanya meneruskan isian dan menampilkan pesan dari API.

## Jenis barang adalah daftar tetap

Konsep semula menyebut tabel `jenis_barang`. Sekarang jenisnya tujuh dan tertulis di kode: AC, kipas, kasur, lemari, meja, kamar mandi, dan lampu. Setiap jenis butuh bentuk 3D sendiri, jadi jenis baru memang selalu berarti perubahan kode. Harga baru per jenis ditambahkan di Sprint 6, saat saran ganti barang dibuat.

## Barang tidak pernah dihapus

Satu baris `barang` adalah satu benda nyata dengan tanggal pasang dan tanggal lepas. Barang di kamar mengikuti daftar di tipenya. Saat tipe kamar atau daftar barangnya berubah:

- barang yang tidak ada lagi di daftar dicatat dilepas hari itu;
- barang baru ditambahkan tanpa tanggal pasang, karena hanya owner yang tahu tanggalnya;
- barang yang dilepas dan dikembalikan pada hari yang sama dianggap salah pilih, sehingga barang semula dipasang lagi beserta tanggalnya.

Peran database `kos_aplikasi` tidak punya izin menghapus baris `barang` dan `kamar`.

## Kamar diarsipkan, tidak dihapus

Kamar di arsip tidak dihitung dan tidak bisa diubah, dan nomornya boleh dipakai kamar lain. Karena itu pemulihan ditolak bila nomornya sudah terpakai. Tipe hanya bisa dihapus bila tidak ada kamar yang memakainya, termasuk kamar di arsip.

## Harga sewa mengikuti izin melihat nominal

Penjaga tanpa izin itu menerima harga kosong dari API, bukan harga yang disembunyikan di layar. Penghuni belum bisa membuka rincian properti sampai kontrak dibuat di Sprint 4.

## "Hari ini" mengikuti zona waktu properti

Tanggal pasang, ganti, dan lepas dihitung di zona waktu kosnya, bukan zona waktu server.
