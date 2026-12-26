# 0008: Tagihan, pembayaran, dan cadangan

Tanggal: 26 Desember 2026 · Status: berlaku

## Hitungan tidak disimpan

Yang disimpan hanya tagihan dan pembayaran. Denda, sisa, dan status dihitung ulang setiap kali dibaca, di `crates/domain/src/tagihan.rs`. Pembayaran menutup tagihan tertua dulu, dan pokok sebelum denda. Karena tidak ada tabel alokasi, membatalkan satu pembayaran tidak bisa meninggalkan hitungan yang salah.

Denda dihitung sampai tanggal uang diterima, bukan tanggal dicatat atau disahkan.

## Periode

- Jatuh tempo adalah hari pertama periodenya. Tanggal 31 menjadi akhir bulan di Februari, lalu kembali ke 31.
- Selalu ada satu tagihan mendatang. Tagihan terbit saat kontrak dibuat, saat pembayaran sah, dan lewat pekerjaan harian.
- Bila tanggal jatuh tempo berbeda dari tanggal masuk, tagihan pertama dihitung per hari sampai tanggal itu. Akhir masa sewa di tengah periode juga dihitung per hari.
- Kontrak yang sudah ada sebelum fitur ini ditagih mulai periode yang sedang berjalan. Untuk kontrak baru dengan tanggal masuk lampau, owner bisa memilih tanggal mulai tagihnya, paling jauh dua tahun ke belakang.
- Perpanjangan, pindah kamar, dan rencana keluar menyusun ulang tagihan yang belum dibayar. Tagihan yang sudah dibayar tidak berubah.

Tagihan ganda dicegah dua kali: kunci di properti dan indeks unik `tagihan_sewa_unik`.

## Pembayaran

| Pencatat | Yang bisa dicatat            | Langsung sah |
| -------- | ---------------------------- | ------------ |
| Owner    | Tunai dan transfer           | Ya           |
| Penjaga  | Setoran tunai                | Tidak        |
| Penghuni | Transfer, wajib dengan bukti | Tidak        |

- Setiap formulir punya satu kunci. Permintaan dengan kunci yang sama tercatat satu kali, walaupun tombolnya ditekan dua kali atau koneksinya putus.
- Jumlah, tanggal, dan cara bayar tidak bisa diubah, dan pembayaran tidak bisa dihapus. Hak itu tidak diberikan di database. Koreksi dilakukan dengan pembatalan beralasan.
- Nomor kuitansi berurutan per usaha kos dan tidak dipakai ulang. PDF-nya dibuat saat dibuka. Hurufnya hanya aksara Latin, dan huruf lain diganti tanda tanya.
- Owner juga bisa membatalkan satu tagihan atau menghapus dendanya.

## Keluar

Kekurangan dari pemeriksaan barang menjadi tagihan tanpa denda. Sisa jaminan bisa dipakai membayar tagihan yang belum lunas, dan tercatat sebagai pembayaran dengan cara bayar "jaminan". Bulan yang sudah dibayar tetapi tidak jadi ditinggali menjadi kelebihan. Aplikasi menampilkannya, tetapi belum mencatat pengembaliannya.

## Bukti transfer

Disimpan di Vercel Blob yang privat dan hanya bisa dibuka lewat API setelah hak aksesnya diperiksa. Foto dikecilkan di browser, dan lokasi pengambilannya ikut terhapus. Jenisnya diperiksa dari isi berkas: JPEG, PNG, WebP, atau PDF, paling besar 4 MB. Berkas yang tidak jadi dipakai dihapus setelah satu hari.

Tanpa `BLOB_READ_WRITE_TOKEN` aplikasi tetap berjalan, tetapi unggah bukti dan cadangan mati. Vercel tidak membuat token itu secara bawaan. Pilih **Add a read-write token env var** saat menyambungkan penyimpanan ke proyek.

Paket Hobby memberi 1 GB dan 2.000 penulisan per bulan. Bila terlampaui, penyimpanannya **terkunci 30 hari**, termasuk cadangannya. Ini alasan lain untuk pindah ke Pro sebelum ada pelanggan.

## Cadangan

Neon paket Free hanya bisa mundur 6 jam. Karena itu pekerjaan harian menyalin seluruh database dengan `pg_dump` ke penyimpanan yang sama dengan bukti transfer, dan menyimpannya 30 hari. Halaman status menampilkan kapan terakhir berhasil. Cadangan yang gagal tidak menghentikan penerbitan tagihan.

Uji di CI mencadangkan database berisi data, memulihkannya ke server PostgreSQL yang kosong, lalu memeriksa jumlah baris semua tabel, login, tagihan, pemisahan antarpelanggan, dan pekerjaan hariannya.

**Batasnya:** cadangan berisi data semua pelanggan, dan disimpan di akun Vercel yang sama dengan aplikasinya. Bila akun itu hilang, keduanya hilang. Salinan di penyedia lain dikerjakan di Sprint 11. Foto bukti transfer juga belum punya salinan kedua.

## Warna di 3D

Hijau lunas, kuning jatuh tempo dalam 7 hari, merah menunggak, abu-abu kosong. Owner dan penjaga bisa menggantinya ke warna hunian. Penghuni hanya melihat status kamarnya sendiri.
