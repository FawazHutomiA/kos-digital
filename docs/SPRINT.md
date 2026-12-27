# Rencana kerja per sprint

Pasangan dari [KONSEP.md](KONSEP.md). Versi 1, 26 Desember 2026.

## Cara kerja

- Satu sprint menghasilkan satu kemampuan utuh yang bisa dicoba, dari database sampai layar.
- Sprint baru dimulai setelah Anda mencoba hasil sprint sebelumnya dan menyetujuinya.
- Ukurannya adalah lingkup kerja, bukan jumlah minggu. Perkiraan tanggal baru masuk akal setelah Sprint 1 selesai dan kecepatannya terlihat.
- Permintaan baru di tengah sprint masuk ke daftar tunggu, kecuali memperbaiki kesalahan.

### Selesai berarti

1. Semua syarat terima sprint terpenuhi dan bisa didemokan.
2. Uji otomatis lolos di CI, termasuk uji hak akses untuk setiap rute baru.
3. Berjalan di ukuran HP dan desktop, dengan keadaan kosong, memuat, dan gagal yang jelas.
4. Perubahan database bisa dijalankan pada data yang sudah ada.
5. Teks antarmuka berbahasa Indonesia, dan dokumen diperbarui jika keputusan berubah.

## Peta sprint

| Sprint        | Hasil                                | Bergantung pada |
| ------------- | ------------------------------------ | --------------- |
| 0             | Fondasi proyek                       | –               |
| 1             | Akun, organisasi, dan hak akses      | 0               |
| 2             | Properti, kamar, dan barang          | 1               |
| 3             | Kos 3D                               | 2               |
| 4             | Penghuni dan kontrak                 | 2               |
| 5             | Tagihan dan pembayaran manual        | 4               |
| 6             | Keluhan, perawatan, dan pengeluaran  | 4               |
| 7             | Portal penghuni, PWA, dan notifikasi | 5, 6            |
| 8             | Laporan dan impor data               | 5, 6            |
| **Gerbang A** | **Pilot terbatas, 2–3 kos**          | 8               |
| 9             | Asisten AI                           | 8               |
| 10            | Paket dan langganan SaaS             | 1               |
| 11            | Keamanan dan kesiapan rilis          | 9, 10           |
| **Gerbang B** | **Rilis berbayar**                   | 11              |
| 12            | Pembayaran online                    | Gerbang A       |

## Sprint 0: Fondasi

**Tujuan:** kerangka frontend, backend, dan database berjalan bersama dengan versi terbaru yang terbukti cocok.

**Lingkup**

- Repositori dengan struktur sesuai konsep bagian 8, termasuk Git
- Lingkungan lokal dengan satu perintah: API dan web, tersambung ke database production di Neon
- CI: format, lint, uji, build, dan pemeriksaan celah keamanan pustaka
- Klien API dibuat otomatis dari OpenAPI
- Dasar desain: warna, huruf, tombol, formulir, dan format pesan kesalahan
- Percobaan kecil untuk lima risiko versi di konsep bagian 8

**Syarat terima**

- Komputer baru bisa menjalankan proyek hanya dengan mengikuti README
- Halaman web menampilkan data dari PostgreSQL lewat API Rust
- Mengubah tipe data di Rust tanpa memperbarui frontend membuat CI gagal
- Hasil percobaan versi dicatat, beserta cadangan yang dipilih bila ada yang tidak cocok

**Status:** selesai dibangun 26 Desember 2026, menunggu persetujuan. Semua pemeriksaan CI lolos di GitHub. Penyesuaian untuk Vercel ada di [keputusan 0003](keputusan/0003-vercel-dan-satu-database.md). Hasil uji versi ada di [catatan keputusan](keputusan/0001-uji-versi.md).

## Sprint 1: Akun, organisasi, dan hak akses

**Tujuan:** tiga peran bisa masuk dan data antarpelanggan terbukti terpisah.

**Lingkup**

- Daftar, masuk, keluar, lupa kata sandi, dan daftar sesi aktif
- Organisasi, keanggotaan, dan penugasan penjaga ke properti
- Undangan sekali pakai lewat tautan dan QR
- Row-Level Security, log audit, dan pembatasan percobaan login

**Syarat terima**

- Owner bisa mengundang penjaga, dan penjaga masuk tanpa memakai email
- Akun organisasi A mendapat "tidak ditemukan" untuk setiap data organisasi B
- Query yang sengaja ditulis tanpa filter organisasi tetap tidak mengembalikan data pelanggan lain
- Undangan yang sudah dipakai atau kedaluwarsa ditolak
- Mencabut akses penjaga langsung mengakhiri sesinya

**Status:** dirilis 26 Desember 2026. Keputusannya ada di [catatan 0004](keputusan/0004-akun-dan-hak-akses.md). Pengiriman tautan lewat email menunggu domain dan penyedia email.

## Sprint 2: Properti, kamar, dan barang

**Tujuan:** owner bisa memasukkan kosnya sendiri.

**Lingkup**

- Panduan awal: nama, zona waktu, lantai, jumlah kamar, ukuran, harga
- Tipe kamar, kamar, dan barang beserta tanggal pasangnya
- Pengarsipan kamar dan tampilan daftar

**Syarat terima**

- Kos 3 lantai dengan 4 kamar per lantai bisa dibuat dari panduan awal
- Nomor kamar ganda dan ukuran di luar batas ditolak dengan pesan yang jelas
- Mengganti tipe tidak menghilangkan riwayat barang
- Penjaga bisa melihat properti tugasnya, tetapi tidak bisa mengubah pengaturannya

**Status:** dirilis 26 Desember 2026. Keputusannya ada di [catatan 0005](keputusan/0005-kamar-dan-barang.md).

## Sprint 3: Kos 3D

**Tujuan:** bangunan 3D dari data asli menjadi layar kerja.

**Lingkup**

- Memindahkan bangunan, perabot, kamera, dan penyusunan otomatis dari prototipe
- Klik lantai, kamar, dan barang, dengan alamat halaman yang bisa dibagikan
- Simulasi susunan perabot dan harga sewa untuk kamar kosong
- Pengganti 2D otomatis jika 3D tidak didukung
- Pengukuran kinerja dengan 100 kamar

**Syarat terima**

- Perubahan kamar di pengaturan langsung terlihat di bangunan
- Perabot tidak bertabrakan atau keluar kamar di semua ukuran yang diizinkan
- 100 kamar berjalan minimal 30 fps di HP uji, atau batasnya disesuaikan berdasarkan hasil ukur
- Semua fungsi 3D juga bisa dilakukan dengan papan ketik lewat tampilan daftar

**Status:** dirilis 26 Desember 2026. 100 kamar berjalan 60 gambar per detik di HP. Keputusannya ada di [catatan 0006](keputusan/0006-bangunan-3d.md).

## Sprint 4: Penghuni dan kontrak

**Tujuan:** siklus penghuni masuk sampai keluar tercatat utuh.

**Lingkup**

- Data penghuni, kontrak, uang jaminan, perpanjangan, dan pindah kamar
- Usulan penghuni baru dari penjaga yang disetujui owner
- Proses keluar dengan pemeriksaan barang dan perhitungan jaminan
- Persetujuan data pribadi, termasuk wali untuk usia di bawah 18 tahun

**Syarat terima**

- Dua kontrak aktif pada kamar yang sama ditolak, walaupun dikirim bersamaan
- Mengubah harga tipe kamar tidak mengubah kontrak berjalan
- Setelah penghuni keluar, riwayat dan sisa kewajibannya tetap ada
- Warna kosong dan terisi tampil benar di 3D

**Status:** dirilis 26 Desember 2026. Keputusannya ada di [catatan 0007](keputusan/0007-penghuni-dan-kontrak.md).

## Sprint 5: Tagihan dan pembayaran manual

**Tujuan:** uang tercatat benar tanpa hitungan tangan.

**Lingkup**

- Tagihan otomatis untuk periode 1, 3, 6, dan 12 bulan
- Denda, cicilan, bukti transfer, setoran tunai, pengesahan, dan pembatalan
- Kuitansi PDF
- Warna pembayaran di 3D
- Pencadangan harian dan uji pemulihan pertama

**Syarat terima**

- Semua kasus uang di prototipe lolos di Rust
- Pekerjaan tagihan yang dijalankan dua kali tidak membuat tagihan ganda
- Tombol bayar yang ditekan dua kali hanya mencatat satu pembayaran
- Setoran penjaga belum mengubah status menjadi lunas sebelum disahkan owner
- Tagihan kontrak tanggal 31 benar melewati Februari
- Cadangan database berhasil dipulihkan ke server kosong

**Status:** dirilis 26 Desember 2026. Keputusannya ada di [catatan 0008](keputusan/0008-tagihan-dan-pembayaran.md). Pemulihan cadangan sudah lolos uji dengan data uji. Pencadangan production pertama berhasil 26 Desember 2026. Pemulihannya dari cadangan production belum dibuktikan.

## Sprint 6: Keluhan, perawatan, dan pengeluaran

**Tujuan:** penjaga punya daftar kerja dan setiap barang punya riwayat.

**Lingkup**

- Keluhan dengan foto dan alur statusnya
- Servis, nota, dan pengeluaran umum
- Saran ganti barang
- Layar tugas penjaga dan ikon keluhan di 3D

**Syarat terima**

- Keluhan berjalan dari laporan sampai konfirmasi, lalu bisa dibuka kembali
- Biaya servis hanya terhitung satu kali di pengeluaran
- Saran ganti muncul tepat pada batas rumusnya
- File yang bukan gambar atau PDF ditolak, dan foto tidak bisa dibuka tanpa hak akses

**Status:** dirilis 26 Desember 2026. Unggah foto dan nota di production belum dibuktikan. Keputusannya ada di [catatan 0009](keputusan/0009-keluhan-dan-pengeluaran.md).

Prototipe bisa dipensiunkan setelah sprint ini.

## Sprint 7: Portal penghuni, PWA, dan notifikasi

**Tujuan:** penghuni memakai aplikasinya sendiri dan pengingat berjalan tanpa WhatsApp.

**Lingkup**

- Portal penghuni: kamar 3D sendiri, tagihan, bukti transfer, keluhan, pengumuman
- Pemasangan ke layar utama
- Kotak masuk, push, dan email dengan pengaturan jadwal

**Syarat terima**

- Respons server untuk penghuni tidak memuat data penghuni lain
- Penghuni bisa menyelesaikan lapor dan unggah bukti di HP tanpa bantuan
- Pengingat terkirim sesuai jadwal dan tidak ganda bila jadwal terpanggil dua kali
- Diuji di HP Android dan iPhone sungguhan

**Status:** dirilis 27 Desember 2026. Uji di HP sungguhan dan penyiapan email masih menunggu. Keputusannya ada di [catatan 0010](keputusan/0010-notifikasi-dan-pwa.md).

## Sprint 8: Laporan dan impor data

**Tujuan:** owner memahami kondisi kosnya dan pelanggan baru mudah pindah.

**Lingkup**

- Dasbor hunian, uang, tunggakan menurut umur, dan barang boros
- Perbandingan properti dan ekspor CSV
- Impor kamar dan penghuni dari CSV atau Excel dengan pratinjau
- Pengukuran pemakaian fitur untuk pilot

**Syarat terima**

- Jumlah di laporan sama dengan jumlah transaksinya
- File impor yang sebagian salah menunjukkan barisnya dan tidak menyimpan data setengah jadi

**Status:** dirilis 27 Desember 2026. Keputusannya ada di [catatan 0011](keputusan/0011-laporan-dan-impor.md).

## Gerbang A: pilot terbatas

Pilot memakai data orang sungguhan, jadi dimulai hanya jika:

- Uji pemisahan pelanggan dan pemulihan cadangan lolos
- Perjanjian data dan kebijakan privasi awal sudah ada
- Owner pilot tahu produk masih diuji dan tetap menyimpan catatan cadangan

Yang diukur: pemakaian 3D dibanding daftar, persentase pengingat yang dibuka, waktu mencatat pembayaran, dan penghuni yang aktif. Angkanya dibaca dengan `pnpm pilot`. Hasilnya dipakai untuk menata ulang sprint berikutnya.

**Status:** ditunda. Sprint 9 dikerjakan lebih dulu, dan yang belum beres dicatat di [CATATAN.md](CATATAN.md).

## Sprint 9: Asisten AI

**Status:** selesai dan sudah dirilis. Pertanyaan bebas sudah dinilai dengan Gemini 3.5 Flash-Lite (65 dari 68 benar), dan selama masa uji memakai versi gratisnya. Untuk penghuni asli perlu kunci berbayar. Gemini 3.8 Flash belum selesai dinilai karena kuota gratisnya 20 permintaan per hari.

**Tujuan:** ketiga peran bisa bertanya tentang datanya dan mendapat jawaban yang benar.

**Lingkup**

- Alat baca per peran, jawaban mengalir, kartu data, dan sorotan 3D
- Tombol pertanyaan umum tanpa AI
- Kuota sementara per organisasi, pencatatan biaya, dan penyamaran nama. Kuota per paket menyusul di Sprint 10
- Pembaruan kebijakan privasi dan persetujuan owner sebelum AI dinyalakan
- Kumpulan uji minimal 60 pertanyaan dari tiga peran, termasuk upaya menipu AI

**Syarat terima**

- Tidak ada alat AI yang bisa menulis data, dibuktikan dengan uji otomatis
- Tidak ada kebocoran data antarperan atau antarpelanggan di seluruh kumpulan uji
- Minimal 95% angka dalam jawaban cocok dengan data
- Pertanyaan yang tidak bisa dijawab dinyatakan apa adanya, tidak dikarang
- Laporan ketepatan dan biaya per model diserahkan kepada Anda untuk dipilih

**Yang perlu disiapkan:** kunci Gemini (sudah ada di Vercel) dengan kuota yang cukup. Uji ini memakai uang sungguhan, jadi anggarannya disetujui dulu.

## Sprint 10: Paket dan langganan SaaS

**Status:** selesai dan sudah dirilis. Lihat [keputusan 0013](keputusan/0013-paket-dan-langganan.md).

**Tujuan:** produk bisa dijual.

**Lingkup**

- Paket, masa coba, batas pemakaian, dan tagihan langganan
- Mode hanya-baca setelah langganan berakhir
- Konsol admin platform dengan akses bantuan berizin
- Halaman depan, harga, dan pendaftaran

**Syarat terima**

- Batas paket ditegakkan di server
- Pelanggan yang berhenti tetap bisa mengekspor datanya
- Admin platform tidak bisa membuka data penghuni tanpa izin owner, dan setiap akses tercatat

Pembayaran langganan bisa dimulai dengan transfer manual jika akun penyedia pembayaran belum disetujui.

## Sprint 11: Keamanan dan kesiapan rilis

**Status:** dirilis 27 Desember 2026. Yang belum: kehilangan data paling lama 15 menit (menunggu Neon berbayar), latihan pemulihan di Neon, dan pemeriksaan dokumen hukum oleh konsultan. Lihat [keputusan 0014](keputusan/0014-keamanan-dan-data-pribadi.md) dan [panduan insiden](PANDUAN-INSIDEN.md).

**Tujuan:** layak dipakai pelanggan berbayar.

**Lingkup**

- Peninjauan keamanan menyeluruh dan perbaikannya
- Verifikasi dua langkah: tersedia untuk owner, wajib untuk admin platform
- Pemeriksaan aksesibilitas untuk alur utama
- Uji beban, pemantauan, peringatan gangguan, dan panduan insiden
- Pemulihan data hingga titik waktu tertentu
- Permintaan salinan dan penghapusan data pribadi
- Dokumen hukum yang sudah diperiksa konsultan

**Syarat terima**

- Tidak ada temuan keamanan tingkat tinggi yang terbuka
- Target mutu di konsep bagian 12 tercapai atau penyimpangannya Anda setujui
- Latihan pemulihan selesai di bawah 4 jam

## Gerbang B: rilis berbayar

Dibuka setelah masalah penting dari pilot selesai, dokumen hukum siap, dan harga ditetapkan.

## Sprint 12: Pembayaran online

**Tujuan:** pembayaran sewa cocok otomatis dengan tagihannya.

**Lingkup**

- Pilihan penyedia dan skema: owner memakai akunnya sendiri, atau subakun di bawah platform
- QRIS dan virtual account
- Pencocokan otomatis, laporan selisih, dan pengembalian dana

**Syarat terima**

- Pemberitahuan pembayaran yang palsu, ganda, atau datang tidak berurutan tidak merusak catatan
- Uang sewa tidak pernah masuk ke rekening platform
- Selisih antara catatan kita dan penyedia terdeteksi setiap hari

**Status:** selesai dibangun 27 Desember 2026, menunggu persetujuan rilis. Semua ujinya memakai Midtrans tiruan. Percobaan dengan Midtrans sungguhan menunggu akun Anda. Biaya, persyaratan, dan keputusannya ada di [catatan 0015](keputusan/0015-pembayaran-online.md).
