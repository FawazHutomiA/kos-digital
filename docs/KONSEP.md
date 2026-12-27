# Konsep SaaS Tom Kos 3D

Versi 1, 26 Desember 2026. Status: disetujui, dikerjakan per sprint.

Dokumen ini menjelaskan apa yang dibangun dan alasannya. Urutan pengerjaannya ada di [SPRINT.md](SPRINT.md). Bagian 14 berisi keputusan yang masih perlu Anda buat.

## 1. Ringkasan

Produk ini adalah aplikasi web berlangganan untuk pemilik kos. Pemilik melihat kosnya sebagai bangunan 3D, mengklik kamar untuk mengurus penghuni, tagihan, dan perbaikan, lalu bertanya kepada asisten AI tentang kondisi kosnya.

| Hal          | Keputusan                                                          |
| ------------ | ------------------------------------------------------------------ |
| Model bisnis | SaaS, satu sistem untuk banyak pelanggan dengan data yang terpisah |
| Pengguna     | Owner, penjaga, dan penghuni, dengan hak akses masing-masing       |
| Peran AI     | Menjawab dan menyarankan. AI tidak bisa mengubah data              |
| Platform     | Web yang bisa dipasang di HP (PWA)                                 |
| WhatsApp     | Tidak dipakai. Gantinya notifikasi di aplikasi, push, dan email    |
| Frontend     | Next.js                                                            |
| Backend      | Rust                                                               |
| Cara kerja   | Per sprint, setiap sprint ditutup dengan demo dan persetujuan Anda |

## 2. Pasar dan nilai lebih

### Pesaing

Pasarnya lebih ramai daripada yang saya sampaikan di awal diskusi. Harga di bawah berasal dari halaman vendor dan artikel perbandingan yang juga ditulis vendor, jadi cek ulang sebelum dipakai untuk keputusan harga.

| Produk      | Harga                                                 | Catatan                                                       |
| ----------- | ----------------------------------------------------- | ------------------------------------------------------------- |
| SuperKos    | Rp6.000–8.000 per kamar per bulan                     | Tagihan otomatis, bayar online, akun staf, scan KTP dengan AI |
| KostPro     | Rp5.000–10.000 per kamar, minimum Rp100.000 per bulan |                                                               |
| KelolaPro   | Gratis; Premium mulai Rp99.000 per bulan              | Bayar online, pengelola tambahan                              |
| Kamaru      | Gratis; Rp49.000 dan Rp89.000 per bulan               | Scan KTP, SIM, dan paspor dengan AI                           |
| Kos Manager | Gratis sampai 3 kamar; Rp59.000 dan Rp99.000          | Penyewa bisa mengisi data masuk dan tanda tangan kontrak      |
| Mamikos     | Paket promosi                                         | Kuat di pencarian penyewa                                     |

### Apa yang benar-benar membedakan

Tagihan otomatis, pengingat, dan bayar online sudah umum. Fitur itu wajib ada, tetapi bukan alasan orang pindah ke produk kita. Tiga hal berikut tidak saya temukan di produk yang dibandingkan. Riset ini singkat, jadi "tidak ditemukan" bukan berarti pasti tidak ada.

1. **Kos 3D sebagai layar kerja.** Status tiap kamar terlihat langsung di bangunan, dan semua pekerjaan dimulai dengan mengklik kamar atau barangnya.
2. **Riwayat per barang.** Setiap AC, kasur, dan lampu punya umur, catatan servis, dan total biaya. Sistem bisa menyarankan kapan barang lebih murah diganti daripada diservis lagi.
3. **AI yang menjawab dari data kos sendiri dan menunjukkannya di 3D.** Contoh: "Siapa yang menunggak lebih dari seminggu?" dijawab dengan daftar, dan kamarnya menyala di bangunan.

Scan KTP dengan AI sudah dimiliki pesaing, jadi "berbasis AI" saja tidak cukup sebagai bahan jualan. Kalimat jualnya: **"Lihat, klik, dan tanya kos Anda."**

### Target pelanggan

Pemilik dengan 20–100 kamar, atau lebih dari satu lokasi, yang memakai penjaga. Mereka paling membutuhkan pembagian hak akses dan pantauan jarak jauh. Pemilik dengan 5 kamar biasanya cukup dengan buku catatan atau aplikasi gratis.

## 3. Pengguna dan hak akses

Satu orang memakai satu akun dan bisa punya peran berbeda di beberapa kos, misalnya owner di satu kos dan penghuni di kos lain.

- **Owner** punya akses penuh ke semua properti miliknya.
- **Penjaga** hanya melihat properti yang ditugaskan kepadanya dan fokus pada pekerjaan harian.
- **Penghuni** hanya melihat kamar, tagihan, dan keluhannya sendiri.

Selain itu ada **admin platform**, yaitu Anda sebagai penjual SaaS. Admin platform mengurus pelanggan dan langganan, dan secara bawaan tidak bisa membuka data penghuni. Akses bantuan hanya terbuka jika owner mengizinkan, berbatas waktu, dan tercatat.

| Fitur                             | Owner            | Penjaga                       | Penghuni                                           |
| --------------------------------- | ---------------- | ----------------------------- | -------------------------------------------------- |
| Bangunan 3D                       | Semua properti   | Properti tugasnya             | Kamar sendiri; kamar lain abu-abu tanpa keterangan |
| Status bayar kamar                | Ya               | Ya, status saja               | Kamar sendiri                                      |
| Harga sewa dan nominal tagihan    | Ya               | Jika diizinkan owner          | Tagihan sendiri                                    |
| Atur bangunan, tipe, harga, denda | Ya               | Tidak                         | Tidak                                              |
| Tambah penghuni dan kontrak       | Ya               | Mengusulkan, owner menyetujui | Tidak                                              |
| Kontak penghuni                   | Ya               | Ya, di properti tugasnya      | Data sendiri                                       |
| Catat uang tunai diterima         | Ya, langsung sah | Ya, menunggu pengesahan owner | Tidak                                              |
| Unggah bukti transfer             | Ya               | Tidak                         | Ya                                                 |
| Sahkan atau batalkan pembayaran   | Ya               | Tidak                         | Tidak                                              |
| Buat keluhan                      | Ya               | Ya                            | Ya, kamar sendiri dan area bersama                 |
| Kerjakan dan tutup keluhan        | Ya               | Ya                            | Memberi konfirmasi sudah beres                     |
| Catat biaya servis                | Ya               | Ya, dengan foto nota          | Tidak                                              |
| Pengeluaran lain dan laporan laba | Ya               | Tidak                         | Tidak                                              |
| Pengumuman                        | Ya               | Ya                            | Membaca                                            |
| Undang pengguna                   | Semua peran      | Penghuni di properti tugasnya | Tidak                                              |
| Tanya AI                          | Semua datanya    | Data operasional propertinya  | Datanya sendiri dan aturan kos                     |
| Langganan SaaS                    | Ya               | Tidak                         | Tidak                                              |
| Ekspor dan hapus data             | Ya               | Tidak                         | Meminta data sendiri                               |

Hak akses diperiksa di server untuk setiap permintaan. Tombol yang disembunyikan di layar hanya untuk kenyamanan, bukan pengaman.

## 4. Modul

### 4.1 Akun dan organisasi

- Owner mendaftar dengan email, lalu membuat organisasi.
- Penjaga dan penghuni masuk lewat tautan undangan atau QR sekali pakai, lalu membuat kata sandi. Nomor HP boleh dipakai sebagai nama pengguna karena tidak semua penghuni aktif memakai email.
- Pengguna tanpa email yang lupa kata sandi meminta tautan baru dari owner. Cara ini menghindari biaya SMS.

### 4.2 Properti dan kamar

- Satu organisasi bisa punya beberapa properti. Setiap properti punya lantai, tipe kamar, kamar, dan barang.
- Tipe kamar menentukan ukuran, harga, dan daftar barang. Harga satu kamar bisa dibuat berbeda.
- Kamar yang pernah dipakai diarsipkan, bukan dihapus, supaya laporan lama tetap benar.
- Data awal bisa diimpor dari file CSV atau Excel, dengan pratinjau sebelum disimpan.

### 4.3 Penghuni dan kontrak

- Alurnya: usulan, akan masuk, aktif, akan keluar, selesai. Yang belum masuk bisa dibatalkan.
- Kontrak menyimpan harga yang disepakati, tanggal tagih, periode bayar (1, 3, 6, atau 12 bulan), dan uang jaminan.
- Perubahan harga tipe kamar tidak mengubah kontrak yang sedang berjalan.
- Tersedia pindah kamar, perpanjangan, dan proses keluar dengan pemeriksaan barang serta perhitungan uang jaminan.
- Tunggakan tetap tercatat setelah penghuni keluar. Prototipe menghapus tagihan yang belum dibayar saat penghuni keluar, dan perilaku itu **tidak** dibawa.

### 4.4 Tagihan dan pembayaran

Aturan berikut sudah diuji di prototipe dan dipindahkan ke Rust:

- Tagihan dibuat otomatis dan selalu tersedia satu tagihan mendatang.
- Tanggal tagih dijaga: tanggal 31 menjadi 28 di Februari, lalu kembali ke 31.
- Status "segera" muncul 7 hari sebelum jatuh tempo.
- Denda bawaan: tenggang 3 hari, Rp10.000 per hari, paling banyak Rp150.000. Owner bisa mengubahnya.

Aturan baru untuk SaaS:

- Pembayaran bisa dicicil. Pembayaran menutup tagihan tertua lebih dulu, dan pokok sebelum denda.
- Aturan denda disalin ke tagihan saat terbit, jadi perubahan aturan tidak berlaku surut.
- Pembayaran yang sudah sah tidak bisa diedit. Koreksi dilakukan dengan pembatalan yang mencantumkan alasan.
- Kuitansi punya nomor urut dan bisa diunduh sebagai PDF.

Ada dua tahap pembayaran:

1. **Manual, untuk rilis pertama.** Penghuni mentransfer langsung ke rekening owner dan mengunggah bukti, lalu owner mengesahkan. Uang tunai lewat penjaga dicatat sebagai setoran yang harus disahkan owner.
2. **Online.** QRIS dan virtual account lewat akun Midtrans milik owner. Uangnya tidak pernah ditampung di rekening kita. Aturannya di [keputusan 0015](keputusan/0015-pembayaran-online.md).

### 4.5 Keluhan dan perawatan

- Penghuni mengklik barang di kamarnya, menulis masalah, dan menambahkan foto.
- Alurnya: baru, dikerjakan, menunggu konfirmasi, selesai. Penghuni bisa membuka kembali jika belum beres.
- Bila pelapor tidak menjawab selama 3 hari, pengelola boleh menutup keluhannya.
- Biaya servis masuk ke riwayat barang dan laporan pengeluaran. Lihat [keputusan 0009](keputusan/0009-keluhan-dan-pengeluaran.md).
- Saran ganti barang muncul jika servis dalam setahun mencapai 3 kali dan biayanya lebih dari 35% harga baru. Rumus ini dihitung kode, bukan AI.

### 4.6 Notifikasi

- Kotak masuk di aplikasi adalah sumber utama. Push dan email hanya salinannya.
- Pengingat dikirim 7 hari sebelum, 1 hari sebelum, dan pada hari jatuh tempo, lalu 3 hari sesudahnya. Jadwalnya bisa diatur.
- Di iPhone, push web baru bekerja setelah aplikasi dipasang ke layar utama. Email menjadi cadangannya.
- Tanpa WhatsApp, risiko terbesarnya adalah pengingat tidak terbaca. Persentase pengingat yang dibuka diukur saat pilot. Lapisan pengirimannya dibuat agar saluran lain bisa ditambahkan kemudian. Lihat [keputusan 0010](keputusan/0010-notifikasi-dan-pwa.md).

### 4.7 Laporan

Hunian, uang masuk, pengeluaran, laba, tunggakan menurut umur, barang paling boros, dan perbandingan antarproperti. Semua bisa diekspor ke CSV. Lihat [keputusan 0011](keputusan/0011-laporan-dan-impor.md).

### 4.8 Langganan SaaS

Paket, masa coba, tagihan langganan, dan batas pemakaian. Jika langganan berakhir, data menjadi hanya-baca dan tetap bisa diekspor. Data pelanggan tidak langsung dihapus atau disandera.

## 5. Kos 3D

### Cara kerja

- Bangunan dibentuk otomatis dari data lantai, tipe, dan ukuran kamar. Owner tidak perlu menggambar.
- Klik kamar membawa kamera masuk. Klik barang membuka riwayatnya.
- Warna: hijau lunas, kuning segera jatuh tempo, merah menunggak, abu-abu kosong, biru terisi, hijau toska dipesan, biru muda akan kosong, dan ikon kunci pas untuk keluhan. Setiap status selalu punya ikon dan teks, tidak hanya warna.
- Kamar kosong bisa dicoba dengan susunan perabot dan simulasi harga sewa.

### Tampilan per peran

- **Owner** melihat warna pembayaran, keluhan, atau hunian, dan bisa menggantinya.
- **Penjaga** mulai dari keluhan yang harus dikerjakan hari ini.
- **Penghuni** langsung masuk ke kamarnya sendiri. Untuk kamar lain server hanya mengirim letak dan ukurannya, jadi tidak ada data orang lain yang bisa diintip lewat browser.

### Batas teknis

- 3D dimuat hanya saat dibuka, supaya halaman lain tetap ringan.
- Setiap fungsi juga tersedia di tampilan daftar. HP lama dan pembaca layar tetap bisa memakai semuanya.
- Prototipe membatasi 4 lantai dan 10 kamar per lantai. Target SaaS adalah 6 lantai dan 100 kamar per properti, dan harus dibuktikan dengan pengukuran di Sprint 3.

## 6. Asisten AI

### Batasan

AI hanya **menjawab dan menyarankan**. Batas ini dijaga oleh kode, bukan hanya instruksi: AI tidak diberi satu pun alat yang bisa menulis data. Saran berupa teks atau tautan ke halaman terkait, dan pengguna sendiri yang menekan tombolnya. Fitur mencatat pengeluaran lewat chat di prototipe tidak dibawa ke versi pertama.

### Contoh

| Peran    | Pertanyaan                                         | Hasil                                          |
| -------- | -------------------------------------------------- | ---------------------------------------------- |
| Owner    | "Siapa yang menunggak lebih dari seminggu?"        | Daftar dengan nominal, kamarnya menyala        |
| Owner    | "Kenapa laba bulan ini turun?"                     | Perbandingan pos pengeluaran dengan bulan lalu |
| Owner    | "AC mana yang sebaiknya diganti?"                  | Barang yang memenuhi rumus, beserta biayanya   |
| Owner    | "Buatkan pesan tagihan yang sopan untuk kamar 102" | Draf teks untuk disalin                        |
| Penjaga  | "Apa yang harus saya kerjakan hari ini?"           | Keluhan diurutkan menurut umur dan jenis       |
| Penghuni | "Tagihan saya berapa dan kapan jatuh tempo?"       | Tagihannya sendiri                             |

### Cara kerja

1. Server menentukan organisasi, peran, dan properti dari sesi login, bukan dari ucapan AI.
2. AI memilih alat baca yang tersedia untuk peran itu, misalnya `daftar_tunggakan` atau `riwayat_barang`.
3. Kode Rust mengambil dan menghitung datanya.
4. Jawaban tampil sebagai teks. Angka penting tampil sebagai kartu data yang berasal langsung dari hasil alat.
5. Alat `sorot_3d` meminta tampilan menyorot kamar. Server memastikan kamar itu boleh dilihat pengguna.

### Keamanan AI

- Isi keluhan ditulis penghuni dan bisa berisi instruksi jebakan. Karena AI tidak punya alat tulis dan alatnya dibatasi peran, instruksi seperti itu tidak bisa mengubah data atau membuka data orang lain.
- Nama penghuni diganti sebutan seperti "penghuni kamar 102" sebelum dikirim ke AI. Nomor HP, dokumen identitas, dan foto tidak pernah dikirim.
- Jika layanan AI gagal, seluruh fungsi lain tetap berjalan.

### Model dan biaya

Backend memakai Gemini lewat HTTP, dibungkus dalam satu modul supaya mudah diganti. Alatnya berjalan di backend kita sendiri. Rinciannya di [keputusan 0012](keputusan/0012-asisten-ai.md).

Perkiraan biaya per pertanyaan, dengan 5.500 token masuk, 1.000 token keluar, dan kurs Rp18.440:

| Model                             | Per pertanyaan | Per 100 pertanyaan |
| --------------------------------- | -------------- | ------------------ |
| Gemini 3.8 Flash mulai 1 Jan 2027 | ± Rp291        | ± Rp29.100         |
| Gemini 3.5 Flash-Lite             | ± Rp77         | ± Rp7.700          |

- Setiap paket punya kuota pertanyaan, dan pemakaian dicatat per organisasi.
- Pertanyaan umum disediakan sebagai tombol yang dijawab langsung oleh kode tanpa biaya AI.
- Model dipilih dengan kumpulan pertanyaan yang sama, lalu Anda memutuskan berdasarkan ketepatan dan biaya.

Selama masa uji dipakai Gemini 3.5 Flash-Lite versi gratis dengan data contoh. Untuk penghuni asli, kuncinya harus dari proyek berbayar, karena isi pertanyaan pada versi gratis dipakai dan bisa dibaca Google.

## 7. Paket harga (usulan awal)

Angka ini hipotesis untuk diuji saat pilot, bukan hasil riset kesediaan membayar. Aturan lengkapnya ada di [keputusan 0013](keputusan/0013-paket-dan-langganan.md).

|                   | Gratis       | Dasar                       | Pro                          |
| ----------------- | ------------ | --------------------------- | ---------------------------- |
| Harga             | Rp0          | Rp6.000 per kamar per bulan | Rp10.000 per kamar per bulan |
| Minimum per bulan | –            | Rp60.000                    | Rp150.000                    |
| Kamar             | Sampai 5     | Tanpa batas                 | Tanpa batas                  |
| Kos 3D            | Ya           | Ya                          | Ya                           |
| Penjaga           | –            | 1                           | Tanpa batas                  |
| Portal penghuni   | Ya           | Ya                          | Ya                           |
| Riwayat barang    | Ya           | Ya                          | Ya                           |
| Laporan           | –            | Ringkas                     | Lengkap                      |
| Unduh semua data  | Ya           | Ya                          | Ya                           |
| Pertanyaan AI     | 10 per bulan | 1 per kamar per bulan       | 5 per kamar per bulan        |

3D tersedia di semua paket karena itulah yang membuat orang mencoba. Pada paket Pro, kuota AI yang habis terpakai berbiaya sekitar Rp1.455 per kamar dengan Gemini 3.8 Flash (15% dari harga) atau Rp385 dengan 3.5 Flash-Lite (4%).

## 8. Arsitektur

```mermaid
flowchart LR
  B[Browser / PWA] --> C[Vercel: satu domain, HTTPS]
  C -->|halaman| N[Next.js]
  C -->|/api| R[API Rust]
  N -->|data awal halaman| R
  R --> P[(PostgreSQL)]
  R --> S[(Penyimpanan file S3)]
  J[Vercel Schedules] -->|sekali sehari| R
  R --> E[Email dan push]
  R --> A[Gemini API]
```

- **Satu backend, bukan microservice.** API dan pekerjaan terjadwal berasal dari satu program Rust. Ini lebih mudah dirawat oleh tim kecil dan modulnya tetap terpisah.
- **Next.js hanya untuk tampilan.** Semua aturan bisnis dan hak akses ada di Rust. Next.js tidak menyentuh database.
- **Satu domain** untuk halaman dan API, sehingga cookie login tetap aman tanpa pengaturan lintas domain.
- **Antrean pekerjaan disimpan di PostgreSQL.** Redis atau Valkey baru ditambahkan jika pengukuran menunjukkan kebutuhan.
- **Tipe data frontend dibuat otomatis** dari spesifikasi OpenAPI milik Rust, sehingga keduanya tidak bisa berbeda diam-diam.

### Teknologi

Versi di bawah adalah rilis stabil terbaru yang saya cek di npm, crates.io, dan situs resminya pada 26 Desember 2026. Versi dikunci di Sprint 0 dan diperbarui terjadwal.

| Bagian            | Pilihan                                | Versi           |
| ----------------- | -------------------------------------- | --------------- |
| Frontend          | Next.js (App Router, Cache Components) | 16.5.3          |
|                   | React                                  | 19.3.1          |
|                   | TypeScript                             | 7.1.2           |
|                   | Tailwind CSS                           | 4.3.5           |
| 3D                | three.js                               | 0.188.0         |
|                   | React Three Fiber / Drei               | 9.8.2 / 10.7.9  |
| Data di browser   | TanStack Query                         | 5.108.9         |
| Validasi formulir | Zod                                    | 4.6.7           |
| Klien API         | Hey API openapi-ts                     | 0.99.0          |
| PWA               | Serwist                                | 9.6.0           |
| Backend           | Rust                                   | 1.101.0         |
|                   | Axum / Tokio                           | 0.8.9 / 1.55.0  |
|                   | SQLx                                   | 0.9.1           |
|                   | utoipa (OpenAPI)                       | 6.0.0           |
|                   | Apalis dan apalis-postgres (antrean)   | 1.5.0 dan 1.3.0 |
|                   | argon2 (kata sandi)                    | 0.6.0           |
|                   | jiff (tanggal)                         | 1.1.1           |
|                   | anthropic (SDK resmi, beta)            | 0.5.0           |
| Database          | PostgreSQL                             | 19.0            |
| Runtime           | Node.js LTS                            | 26.15.1         |
| Pengujian         | Vitest / Playwright                    | 5.1.2 / 1.66.1  |

Memakai versi terbaru membawa lima risiko, dan semuanya sudah diuji di Sprint 0. Rinciannya ada di [catatan uji versi](keputusan/0001-uji-versi.md).

- **PostgreSQL 18.7** dipakai, karena itu versi yang dibuat Neon lewat Vercel. PostgreSQL 19 juga sudah terbukti cocok. Databasenya di Singapura, karena belum ada wilayah Jakarta. Lihat [keputusan 0003](keputusan/0003-vercel-dan-satu-database.md).
- **React Three Fiber** cocok, tetapi hanya mendukung React di bawah 19.4. React tidak boleh dinaikkan lebih dulu.
- **TypeScript 7** cocok dengan Next.js, tetapi tidak dengan generator klien API. Generatornya dipisah dan memakai TypeScript 6.
- **Push notification** ditulis sendiri dengan `ring`, tanpa pustaka tambahan. Lihat [keputusan 0010](keputusan/0010-notifikasi-dan-pwa.md).
- **SQLx dengan jiff** cocok.

### Struktur kode

```text
apps/web            Next.js
  app/(publik)      halaman depan, harga, masuk
  app/(owner)       dasbor owner
  app/(penjaga)     tugas penjaga
  app/(penghuni)    portal penghuni
  komponen/kos3d    bangunan, kamera, perabot
crates/domain       aturan uang, kontrak, status (tanpa database)
crates/db           query dan migrasi
crates/api          Axum, login, hak akses
crates/worker       tagihan otomatis, pengingat, notifikasi
crates/kabar        pengirim push dan email
crates/ai           alat baca dan sambungan ke Gemini
crates/bayar        sambungan ke Midtrans
alat/klien-api      pembuat klien API untuk frontend
docs                konsep, sprint, catatan keputusan
```

## 9. Model data

Uang disimpan sebagai bilangan bulat rupiah. Tanggal tagihan disimpan sebagai tanggal tanpa jam dan dihitung menurut zona waktu properti (WIB, WITA, atau WIT).

| Kelompok   | Tabel                                                                                                          | Isi utama                                                    |
| ---------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Akun       | `pengguna`, `sesi`, `undangan`, `tautan_sandi`, `percobaan`                                                    | Login, sesi aktif, undangan sekali pakai                     |
| Organisasi | `organisasi`, `keanggotaan`, `penugasan`                                                                       | Pelanggan SaaS, peran, properti tugas penjaga                |
| Properti   | `properti`, `tipe_kamar`, `kamar`                                                                              | Lantai, ukuran, harga                                        |
| Barang     | `barang`, `harga_barang`                                                                                       | Umur, harga baru. Servis ada di `pengeluaran`                |
| Hunian     | `penghuni`, `kontrak`, `ketentuan_kontrak`, `pemeriksaan_barang`, `potongan_jaminan`                           | Data orang, kesepakatan, jaminan                             |
| Uang       | `tagihan`, `pembayaran`, `pengembalian`, `urutan_kuitansi`, `pengeluaran`, `akun_midtrans`, `transaksi_online` | Pokok, denda, cicilan, uang tunai penjaga, pembayaran online |
| Layanan    | `keluhan`, `keluhan_foto`, `keluhan_log`, `pengumuman`, `notifikasi`, `langganan_push`, `kunci_push`           | Alur kerja dan pesan                                         |
| File       | `berkas`                                                                                                       | Bukti transfer, foto, nota                                   |
| AI         | `percakapan`, `pesan_ai`, `pemakaian_ai`                                                                       | Riwayat dan kuota                                            |
| SaaS       | `langganan`, `faktur`, `izin_bantuan`, `akses_bantuan`, `admin_platform`                                       | Tagihan kepada pelanggan                                     |
| Pengawasan | `log_audit`                                                                                                    | Siapa mengubah apa dan kapan                                 |

Aturan yang dijaga database:

- Setiap tabel milik pelanggan punya `organisasi_id`, dan hubungan antartabel menyertakannya. Kamar milik organisasi A tidak bisa dipasangkan dengan kontrak organisasi B.
- Satu kamar hanya punya satu kontrak aktif pada waktu yang sama.
- Satu kontrak hanya punya satu tagihan per periode, walaupun pekerjaan otomatis berjalan dua kali.
- Pembayaran yang sudah dicatat tidak bisa diubah jumlahnya atau dihapus.

## 10. API

REST dengan awalan `/api/v1`. Contohnya:

| Rute                               | Fungsi                                | Peran                                       |
| ---------------------------------- | ------------------------------------- | ------------------------------------------- |
| `POST /auth/masuk`                 | Login                                 | Semua                                       |
| `GET /properti/{id}`               | Kamar, tipe, dan data 3D              | Semua; penghuni hanya kamarnya sendiri      |
| `POST /kontrak`                    | Penghuni masuk                        | Owner; penjaga sebagai usulan               |
| `POST /kontrak/{id}/akhiri`        | Proses keluar                         | Owner                                       |
| `GET /tagihan`                     | Daftar tagihan                        | Semua; nominal untuk penjaga bila diizinkan |
| `POST /kontrak/{id}/pembayaran`    | Bukti transfer atau tunai             | Semua, sesuai matriks                       |
| `POST /pembayaran/{id}/sahkan`     | Pengesahan                            | Owner                                       |
| `POST /kontrak/{id}/bayar-online`  | Halaman bayar di Midtrans             | Penghuni                                    |
| `POST /pembayaran/{id}/kembalikan` | Pengembalian uang                     | Owner                                       |
| `POST /keluhan`                    | Lapor masalah                         | Semua                                       |
| `GET /notifikasi`                  | Kotak masuk sendiri                   | Semua                                       |
| `POST /pengumuman`                 | Kabar ke semua penghuni satu properti | Owner, penjaga                              |
| `POST /ai/tanya`                   | Jawaban mengalir                      | Semua, sesuai kuota                         |

- Permintaan yang menyangkut uang memakai kunci idempotensi, sehingga menekan tombol dua kali tidak mencatat dua pembayaran.
- Pesan kesalahan punya kode tetap dan teks bahasa Indonesia.
- Data milik organisasi lain dijawab "tidak ditemukan", bukan "tidak boleh", supaya keberadaannya tidak bocor.

## 11. Keamanan dan data pribadi

### Pemisahan data pelanggan

Kebocoran antarpelanggan adalah risiko terbesar SaaS ini, jadi ada tiga lapis:

1. API memeriksa keanggotaan, peran, dan properti.
2. PostgreSQL Row-Level Security menolak baris organisasi lain walaupun query salah tulis.
3. Pengujian otomatis mencoba setiap rute memakai akun organisasi lain dan peran yang salah. Rute baru tanpa uji ini menggagalkan build.

Data pelanggan juga tidak boleh masuk ke cache bersama Next.js.

### Pengamanan lain

- Kata sandi di-hash dengan Argon2id. Sesi disimpan di server dengan cookie yang tidak bisa dibaca skrip, sehingga bisa dicabut kapan saja.
- Percobaan login dibatasi. Verifikasi dua langkah tersedia untuk owner dan wajib untuk admin platform.
- File hanya bisa dibuka lewat tautan sementara. Jenis dan ukurannya diperiksa.
- Database dicadangkan setiap hari dan pemulihannya benar-benar diuji.
- Halaman hanya boleh memuat skrip, gambar, dan data dari domainnya sendiri.
- Production diperiksa dari luar setiap 15 menit. Langkah saat ada gangguan ada di [panduan insiden](PANDUAN-INSIDEN.md).

### UU PDP

Aturan pelaksananya, PP 33/2026, berlaku 16 Januari 2027, jadi sudah berlaku sebelum produk ini dirilis. Poin di bawah berasal dari ringkasan pihak ketiga dan **harus diperiksa konsultan hukum**.

- Untuk data penghuni, owner kemungkinan berposisi sebagai pengendali data dan kita sebagai prosesor. Perlu perjanjian tertulis saat owner mendaftar.
- Layanan lain yang kita pakai, seperti hosting, email, dan AI, perlu disebutkan dan disetujui owner. Pemrosesan AI di luar negeri terkena aturan transfer data.
- Jika terjadi kebocoran, UU 27/2022 Pasal 46 mewajibkan pemberitahuan tertulis paling lambat 3 × 24 jam. Target internal kita adalah memberi tahu owner dalam 24 jam.
- Penghuni di bawah 18 tahun membutuhkan persetujuan orang tua atau wali. Ini relevan untuk kos pelajar dan mahasiswa baru.
- Foto KTP tidak disimpan pada versi pertama. Data yang tidak kita simpan tidak bisa bocor.
- Penghuni bisa meminta salinan, koreksi, dan penghapusan data. Catatan keuangan disimpan sesuai kewajiban hukum setelah identitasnya dilepas bila memungkinkan.

## 12. Target mutu

| Hal                                          | Target                                                 |
| -------------------------------------------- | ------------------------------------------------------ |
| Halaman utama di HP kelas menengah dengan 4G | Isi utama tampil dalam 2,5 detik                       |
| Respons API, 95% permintaan                  | Di bawah 300 ms, tidak termasuk AI                     |
| 3D dengan 100 kamar                          | Minimal 30 fps di HP uji                               |
| Ketersediaan                                 | 99,5% per bulan                                        |
| Kehilangan data maksimum                     | 24 jam saat pilot, 15 menit saat rilis berbayar        |
| Pemulihan layanan                            | Di bawah 4 jam                                         |
| Aksesibilitas                                | WCAG 2.2 AA untuk alur utama                           |
| Uji aturan uang                              | Semua kasus prototipe lolos di Rust, ditambah uji acak |

## 13. Yang dibawa dari prototipe

| Bagian                                           | Perlakuan                                                |
| ------------------------------------------------ | -------------------------------------------------------- |
| Aturan denda, status, tanggal tagih, saran ganti | Ditulis ulang di Rust; kasus ujinya dibawa               |
| Penyusunan perabot otomatis                      | Dibawa ke frontend sebagai TypeScript                    |
| Bangunan, kamera, dan bentuk perabot             | Dipindahkan ke React Three Fiber                         |
| Tata letak dan bahasa antarmuka                  | Menjadi acuan desain                                     |
| AI berbasis kata kunci                           | Diganti AI sungguhan; tombol cepatnya tetap memakai kode |
| Penyimpanan di browser                           | Tidak dibawa                                             |

Prototipe tetap disimpan sebagai pembanding perilaku sampai Sprint 6 selesai.

## 14. Keputusan yang dibutuhkan dari Anda

Pilihan bawaan dipakai jika tidak ada masukan. Tidak ada yang menghalangi Sprint 0.

| Keputusan                               | Pilihan bawaan                  | Paling lambat |
| --------------------------------------- | ------------------------------- | ------------- |
| Penjaga boleh melihat harga dan nominal | Tidak, owner bisa mengizinkan   | Sprint 1      |
| Nama produk dan domain                  | "Tom Kos", domain belum dipilih | Sprint 1      |
| Pembayaran rilis pertama                | Manual dengan bukti transfer    | Sprint 5      |
| Kos untuk pilot                         | 2–3 kos kenalan                 | Sprint 8      |
| Model AI                                | Gemini 3.5 Flash-Lite           | Sprint 9      |
| Harga paket                             | Tabel di bagian 7               | Sprint 10     |
| Badan usaha dan konsultan hukum         | Belum ada                       | Sprint 11     |

## 15. Risiko

| Risiko                                     | Penanganan                                                               |
| ------------------------------------------ | ------------------------------------------------------------------------ |
| 3D menarik saat demo tetapi jarang dipakai | Ukur pemakaian saat pilot. Tampilan daftar selalu tersedia               |
| Penghuni tidak mau memasang aplikasi       | Berjalan di browser tanpa pemasangan. Owner tetap bisa mencatat sendiri  |
| Pengingat tidak terbaca tanpa WhatsApp     | Ukur saat pilot, lalu pertimbangkan saluran tambahan                     |
| Biaya AI melebihi harga langganan          | Kuota, tombol tanpa AI, dan pilihan model                                |
| Data bocor antarpelanggan                  | Tiga lapis pemisahan dan uji otomatis                                    |
| Pesaing meniru 3D                          | Nilai jangka panjang ada pada riwayat barang dan data kos yang terkumpul |
| Pustaka terbaru belum stabil               | Versi dikunci dan cadangan disiapkan di Sprint 0                         |
| Lingkup melebar                            | Permintaan baru masuk daftar tunggu, bukan ke sprint yang berjalan       |

## 16. Di luar versi pertama

WhatsApp, aplikasi Android dan iOS asli, pencarian kos untuk umum, scan KTP, AI yang menjalankan tindakan, foto kamar menjadi 3D, sewa harian, kunci pintu pintar, dan token listrik.

## Sumber

- Pesaing: [harga SuperKos](https://superkos.id/pricing/), [harga KostPro](https://kost-pro.com/harga), [perbandingan oleh Kos Manager](https://kosmanager.id/aplikasi-manajemen-kos-terbaik.html), [perbandingan oleh KelolaPro](https://kelolapro.com/aplikasi-manajemen-kost-terbaik)
- Data pribadi: [Pasal 46 UU 27/2022](https://pasal.id/peraturan/uu/uu-no-27-tahun-2022/pasal-46), [PP 33/2026 menurut SIP Law Firm](https://siplawfirm.id/id/publikasi/pp-33-2026-pelindungan-data-pribadi-kewajiban-korporasi), [tanggal berlaku dan data anak menurut Katadata](https://katadata.co.id/amp/finansial/makro/6a9979b7c5745/pp-pelindungan-data-pribadi-berlaku-januari-2027-ini-aturan-baru-data-anak)
- Teknologi: [Next.js 16.4 dan Cache Components](https://nextjs.org/blog/next-16-4)
- AI: [harga Gemini](https://ai.google.dev/gemini-api/docs/pricing), [ketentuan Gemini API](https://ai.google.dev/gemini-api/terms)
- Kurs: [JISDOR Bank Indonesia](https://www.bi.go.id/id/statistik/informasi-kurs/jisdor/default.aspx), dibulatkan dari data 22–23 Desember 2026
