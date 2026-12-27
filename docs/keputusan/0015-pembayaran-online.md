# 0015: Pembayaran online

Tanggal: 27 Desember 2026 · Status: berlaku. Belum pernah dicoba dengan Midtrans sungguhan.

## Penyedia dan skema

**Midtrans, dengan akun milik owner sendiri.** Owner menyambungkan server key-nya, dan penghuni membayar di halaman Midtrans (Snap). Uangnya langsung masuk ke akun owner. Tom Kos tidak punya akun penampung, jadi uang sewa tidak mungkin lewat rekening kita.

| Hal           | Midtrans                                                                      | Xendit                                                                   |
| ------------- | ----------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| Owner pribadi | Diterima dengan KTP                                                           | Perorangan dan perseroan perorangan sedang tidak diterima                |
| Biaya         | QRIS 0,7%, virtual account Rp4.000 per transaksi berhasil. Pendaftaran gratis | Minimum bulanan USD 50. Halaman harga tidak bisa dibuka saat diperiksa   |
| Uang ke owner | Langsung                                                                      | Perlu subakun di bawah platform, atau akun sendiri dengan syarat di atas |

Angkanya dibaca dari situs resmi masing-masing pada 27 Desember 2026. Menurut Midtrans, biaya virtual account belum termasuk PPN. Yang belum ditemukan jawabannya: cara bayar mana saja yang boleh dipakai akun perorangan, dan apakah ada biaya bulanan.

Subakun di bawah platform tidak dipilih karena membuat Tom Kos ikut mengurus uang milik orang lain, beserta izin dan pemeriksaannya.

## Kabar dari Midtrans tidak dipercaya begitu saja

1. Tanda tangannya diperiksa dengan server key owner. Yang salah dijawab "tidak ditemukan".
2. Isinya hanya dipakai untuk mengetahui pesanan mana yang berubah. Keadaan dan jumlahnya selalu ditanyakan langsung ke Midtrans.
3. Pencatatannya berjalan satu per satu untuk setiap properti, dan satu pesanan hanya bisa menghasilkan satu pembayaran.

Dengan begitu kabar yang palsu, ganda, terlambat, atau terbalik urutannya tidak mengubah catatan. Bila kabarnya tidak sampai, halaman hasil, jadwal setiap jam, dan jadwal harian tetap menemukannya.

## Aturan

- Penghuni membayar paling sedikit Rp10.000 atau seluruh sisanya bila lebih kecil, dan paling banyak seluruh sisa tagihannya.
- Halaman bayar berlaku 24 jam. Jumlah yang sama memakai halaman yang sama. Paling banyak sepuluh halaman baru sehari untuk satu kontrak.
- Midtrans hanya menerima nomor pesanan, jumlah, serta nomor kamar dan nama properti. Nama dan nomor HP penghuni tidak dikirim.
- Server key hanya bisa dipasang owner yang masuk dengan verifikasi dua langkah. Semua owner dikabari setiap kali akunnya diganti atau dilepas.
- Server key disimpan terenkripsi dengan `KUNCI_PEMBAYARAN`, terikat pada barisnya, dan tidak pernah dikirim ke browser. Kunci lama dibuang setelah tidak ada halaman bayar yang masih memakainya.
- Key dari Sandbox langsung dikenali. Owner bisa mencoba alurnya, tetapi penghuni tidak bisa memakainya dan hasilnya tidak masuk pembukuan.

## Selisih

Setiap hari semua pesanan yang masih menunggu, dan yang lunas dalam 45 hari terakhir, ditanyakan lagi ke Midtrans. Owner dikabari dan melihatnya di "Perlu diperiksa" bila:

- jumlah yang masuk tidak sama dengan yang diminta. Uangnya tidak dicatat sendiri;
- catatan kita lunas, tetapi Midtrans tidak;
- jumlah yang dikembalikan berbeda.

Batasnya: Midtrans tidak menyediakan daftar semua transaksi lewat API ini. Pembayaran yang dibuat owner langsung di dasbor Midtrans, tanpa Tom Kos, tidak ikut dicocokkan.

## Pengembalian

- Uang yang sudah masuk online tidak bisa "dibatalkan", hanya dikembalikan. Pengembalian mengurangi uang masuk pada tanggal dikembalikannya, dan tagihannya terbuka lagi.
- QRIS bisa dikembalikan lewat Midtrans, dan perlu verifikasi dua langkah. Virtual account tidak bisa, jadi owner mentransfernya sendiri lalu mencatatnya.
- Pembayaran tunai dan transfer yang kelebihan juga bisa dicatat pengembaliannya.
- Bila jawaban Midtrans tidak sampai, statusnya "sedang dikembalikan" dan uangnya tetap dipesan, supaya tidak terkirim dua kali. Setelah 24 jam tanpa jejak di Midtrans, statusnya menjadi gagal.
- Pengembalian yang dibuat di dasbor Midtrans dicatat sendiri.

## Belum tercakup

- Biaya Midtrans tidak dibaca. Laporan mencatat jumlah yang dibayar penghuni, bukan yang diterima owner setelah dipotong.
- Langganan Tom Kos sendiri tetap dibayar dengan transfer.

## Sumber

[Biaya Midtrans](https://midtrans.com/id/biaya), [Midtrans Passport](https://midtrans.com/id/passport), dan dokumentasi [Midtrans](https://docs.midtrans.com).
