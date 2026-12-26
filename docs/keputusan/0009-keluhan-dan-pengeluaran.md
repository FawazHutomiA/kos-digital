# 0009: Keluhan, servis, dan pengeluaran

Tanggal: 26 Desember 2026 · Status: berlaku

## Alur keluhan

| Dari                                  | Langkah          | Menjadi             | Oleh                                         |
| ------------------------------------- | ---------------- | ------------------- | -------------------------------------------- |
| Baru                                  | Mulai kerjakan   | Dikerjakan          | Owner, penjaga                               |
| Baru, dikerjakan                      | Sudah dibereskan | Menunggu konfirmasi | Owner, penjaga                               |
| Baru, dikerjakan, menunggu konfirmasi | Tutup            | Selesai             | Pelapor                                      |
| Menunggu konfirmasi                   | Tutup            | Selesai             | Owner, penjaga, setelah 3 hari tanpa jawaban |
| Menunggu konfirmasi, selesai          | Buka lagi        | Baru                | Pelapor, owner, penjaga, wajib dengan alasan |

- Batas 3 hari ditambahkan supaya keluhan tidak menggantung bila penghuni tidak pernah menjawab.
- Laporan yang dibuat owner atau penjaga sendiri langsung selesai saat dibereskan, karena tidak ada orang lain yang perlu memastikan.
- Aturannya ada di `crates/domain/src/perawatan.rs`. API mengirim daftar langkah yang boleh diambil, dan halaman hanya menampilkan tombolnya.
- Setiap perubahan tercatat di `keluhan_log`, yang tidak bisa diubah atau dihapus.
- Penghuni hanya melihat laporannya sendiri. Ia bisa melapor untuk kamarnya dan area bersama di kos tempatnya tinggal, paling banyak 10 yang belum selesai.

## Servis adalah pengeluaran

Rencana awal punya tabel `servis` dan `pengeluaran` yang terpisah. Sekarang servis adalah baris `pengeluaran` yang menyebut barangnya. Karena barisnya hanya satu, biayanya tidak mungkin terhitung dua kali.

- Servis hanya bisa dicatat dari barang atau keluhannya. Halaman pengeluaran menolak kategori servis.
- Penjaga boleh mencatat servis di properti tugasnya, dan wajib melampirkan nota bila ada biayanya. Pengeluaran lain dan jumlah bulanan hanya untuk owner.
- Pengeluaran tidak bisa diubah atau dihapus. Koreksi dilakukan dengan pembatalan beralasan. Yang dibatalkan tetap terlihat, tetapi tidak dihitung di jumlah maupun riwayat barang.

## Saran ganti

Muncul bila dalam 365 hari terakhir barang sudah diservis 3 kali atau lebih **dan** biayanya lebih dari 35% harga barang baru. Tepat 35% belum. Harga barang baru diisi owner per jenis di pengaturan properti. Tanpa harga, sarannya tidak dihitung, supaya aplikasi tidak menebak.

## Foto dan nota

Memakai jalur yang sama dengan bukti transfer di [catatan 0008](0008-tagihan-dan-pembayaran.md): Vercel Blob privat, jenis diperiksa dari isinya, paling besar 4 MB. Satu keluhan paling banyak 3 foto. Berkas hanya bisa dilampirkan oleh pengunggahnya dan hanya di properti yang sama. Foto dibuka lewat keluhannya, jadi hak aksesnya selalu sama dengan keluhan itu.

Tabel baru yang memakai berkas wajib ditambahkan ke daftar `BEBAS` di `crates/db/src/berkas.rs`, karena pembersihan harian membuang berkas yang tidak dipakai.

## Di 3D

Nomor kamar yang punya keluhan diberi ikon kunci pas dan warna ungu. Labelnya tetap tampil walaupun label kamar lain disembunyikan karena terlalu rapat. Penjaga mulai dari warna keluhan, owner dari warna pembayaran.
