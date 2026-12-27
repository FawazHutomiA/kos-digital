# 0013: Paket dan langganan

Tanggal: 27 Desember 2026 · Status: berlaku, harga masih hipotesis

## Paket

- Harga dan batasnya ada di `crates/domain/src/langganan.rs`. Halaman depan menyalinnya di `apps/web/lib/paket.ts`, dan uji browser gagal bila harganya berbeda.
- Setiap kos baru mendapat masa coba Pro 30 hari. Kos yang sudah ada saat fitur ini dirilis mendapat 90 hari.
- Masa coba hanya sekali untuk setiap orang. Usaha kedua mulai dari paket Gratis, dan baru bisa dibuat setelah yang pertama berlangganan.
- Kuota asisten dihitung dari jumlah kamar, paling sedikit sebanyak kamar yang tercakup harga minimum: 10 untuk Dasar dan 75 untuk Pro. Selama masa coba paling banyak 100.
- Laporan paket Dasar berisi angka bulan itu, pengeluaran, dan tunggakan. Tren, perbandingan properti, barang boros, dan unduhan CSV hanya di Pro.

## Batas ditegakkan di server

- Kamar dihitung saat membuat properti, menambah, mengimpor, dan memulihkan kamar. Penjaga dihitung saat diundang, termasuk undangan yang belum dipakai, dan sekali lagi saat bergabung. Penambahan di satu kos bergiliran, jadi dua permintaan bersamaan tidak bisa melewati batas.
- Aplikasi tidak punya izin PostgreSQL untuk mengubah paket atau pelunasan dari dalam ruang pelanggan.

## Setelah langganan berakhir

- Ada tenggang 7 hari dengan semua fungsi. Setelah itu kosnya hanya-baca.
- Kos yang muat di paket Gratis pindah sendiri pada hari terakhir tenggang.
- Penguncian ada di satu tempat, yaitu `Anggota` di `crates/api/src/masuk.rs`. Rute baru yang mengubah data terkunci dengan sendirinya. Yang tetap boleh hanya yang tertulis di sana, misalnya berlangganan lagi dan mencabut akses orang.
- Kos hanya-baca tidak menerbitkan tagihan dan tidak mengirim pengingat.
- Semua data tetap bisa diunduh sebagai ZIP berisi CSV di semua keadaan. Foto dan bukti transfer belum ikut.

## Pembayaran manual

- Owner memilih paket dan jangka 1, 3, 6, atau 12 bulan, mentransfer, lalu mengisi nama pemilik rekening. Admin mencocokkannya dengan mutasi dan mengesahkan.
- Sisa masa coba dan sisa langganan yang sama tidak hangus. Naik dari Dasar ke Pro berlaku hari itu juga, dan sisa Dasar menjadi potongan.
- Selama rekening tujuan belum diisi admin, langganan berbayar tertutup dan masa berlaku semua kos diperpanjang sendiri. Jadi tidak ada kos yang terkunci karena tidak punya cara membayar.
- **Batasnya:** kamar yang ditambah di tengah masa berlaku baru ditagih di pembayaran berikutnya. Konsol menampilkan jumlah kamar saat dibayar dan sekarang.

## Admin platform

- Admin hanya bisa ditunjuk dari terminal dengan `pnpm akun:admin`, tidak pernah lewat API.
- Konsol berisi nama kos, kontak owner, paket, dan jumlah pemakaian. Tidak ada data penghuni.
- Owner bisa memberi izin melihat selama 1 jam, 1 hari, atau 3 hari. Admin tidak bisa mengubah atau mengunduh laporan dan ekspor. Setiap permintaan tercatat, juga yang ditolak, dan owner bisa membacanya.
- Pencatatan dan pemeriksaan izinnya satu perintah SQL, jadi tidak ada akses yang lolos tanpa catatan.
- Verifikasi dua langkah untuk admin baru ada di Sprint 11.
