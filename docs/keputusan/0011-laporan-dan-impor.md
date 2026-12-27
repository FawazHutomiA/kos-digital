# 0011: Laporan, impor data, dan angka pilot

Tanggal: 27 Desember 2026 · Status: berlaku

## Laporan

Dasbor dan CSV dihitung dari satu daftar transaksi yang sama di `crates/api/src/laporan.rs`. Karena itu jumlah di layar selalu sama dengan jumlah barisnya. Laporan hanya untuk owner.

**Uang masuk** dicatat pada tanggal uangnya diterima, dan hanya yang sudah disahkan:

- pembayaran tunai dan transfer
- tagihan yang dilunasi dari uang jaminan
- ganti rugi yang dipotong dari uang jaminan saat penghuni keluar, paling banyak sebesar jaminannya

**Pengeluaran** adalah yang tidak dibatalkan. **Laba** adalah uang masuk dikurangi pengeluaran.

- Menerima dan mengembalikan uang jaminan tidak dihitung, karena uang itu milik penghuni.
- Pengembalian kelebihan bayar belum bisa dicatat di aplikasi, jadi belum mengurangi uang masuk.
- Tunggakan selalu keadaan hari ini, termasuk denda, dengan hitungan yang sama seperti halaman Tagihan. Umurnya dibagi menjadi 1 sampai 7, 8 sampai 30, 31 sampai 90, dan lebih dari 90 hari.
- Hunian dihitung pada akhir bulan, atau hari ini untuk bulan yang sedang berjalan. Pada hari keluarnya, kamar sudah terhitung kosong.
- Barang paling boros menjumlahkan biaya servis setahun terakhir per barang.

## Ekspor CSV

- Pemisahnya titik koma dan hurufnya UTF-8 bertanda, supaya langsung rapi di Excel berbahasa Indonesia. Google Sheets juga membacanya.
- Teks yang diawali `=`, `+`, `-`, atau `@` diberi tanda kutip di depannya, supaya nama buatan pengguna tidak dijalankan sebagai rumus.
- Tidak ada baris jumlah, supaya menjumlahkan kolomnya tidak menghasilkan angka ganda.
- Setiap unduhan dicatat di riwayat, karena sebagian memuat nama penghuni.

## Impor

Pratinjau dan penyimpanan memakai satu alamat API dan pemeriksaan yang sama. Filenya dikirim lagi saat disimpan dan diperiksa ulang, jadi tidak ada data sementara di server. Bila ada satu baris yang salah, tidak ada yang disimpan. Bila semuanya benar, semuanya disimpan dalam satu transaksi.

- Satu baris untuk satu kamar. Hanya kolom `Nomor kamar` yang wajib ada.
- Kolom yang tidak dikenal, misalnya nomor KTP, disebutkan dan tidak disimpan.
- Kamar yang sudah tercatat tidak pernah diubah. Bila isinya berbeda, barisnya dianggap salah.
- Nama dan nomor HP yang sama dianggap orang yang sama.
- Aturan kontraknya sama dengan formulir, yaitu `RencanaKontrak` di `crates/api/src/kontrak.rs`.
- Owner menyatakan bahwa semua penghuni atau walinya sudah setuju datanya disimpan.
- Properti baru boleh dibuat tanpa kamar, supaya semua kamarnya bisa diimpor.

Batasnya 1 MB dan 1.000 baris. File Excel dibuka dengan `calamine`, setelah isi zip-nya dihitung lebih dulu supaya file kecil yang mengembang sangat besar tidak menghabiskan memori. Hanya lembar pertama yang terlihat yang dibaca. File `.xls` lama dan file berkata sandi ditolak dengan petunjuk.

Contoh filenya ada di `apps/web/public/contoh-impor.csv` dan ikut diuji.

## Angka pilot

Tabel `pemakaian` hanya menyimpan jumlah per kos, hari, fitur, dan peran. Siapa yang memakai tidak dicatat. Angkanya dibaca admin dengan `pnpm pilot`, untuk 30 hari terakhir:

| Yang diukur               | Sumber                                                           |
| ------------------------- | ---------------------------------------------------------------- |
| 3D dibanding daftar       | Berapa kali halaman Bangunan 3D dan Kamar dibuka                 |
| Pengingat yang dibuka     | Kabar tagihan di kotak masuk yang sudah dibaca                   |
| Waktu mencatat pembayaran | Dari formulir dibuka sampai tersimpan, paling lama 10 menit      |
| Penghuni yang aktif       | Penghuni berkontrak aktif yang memakai akunnya dalam 30 hari ini |
