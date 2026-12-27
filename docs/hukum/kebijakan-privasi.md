# Kebijakan privasi Tom Kos

> **DRAF. Belum diperiksa konsultan hukum dan belum berlaku.** Bagian dalam kurung siku harus diisi. Draf ini menjelaskan cara kerja aplikasi per 27 Desember 2026.

## Siapa kami

Tom Kos dijalankan oleh [nama badan usaha], [alamat]. Pertanyaan tentang data pribadi dikirim ke [email atau nomor].

Untuk data penghuni, pemilik kos menentukan data apa yang disimpan dan untuk apa. Kami menyimpannya atas permintaan pemilik kos. [Konsultan: pastikan pembagian pengendali dan prosesor.]

## Data yang disimpan

| Milik siapa                | Data                                                                                                             |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Semua pemakai akun         | Nama, email atau nomor HP, kata sandi yang sudah diacak, jenis perangkat, dan waktu masuk                        |
| Penghuni                   | Nama, nomor HP, kamar, masa sewa, harga, jaminan, tagihan, pembayaran, bukti transfer, serta keluhan dan fotonya |
| Penghuni di bawah 18 tahun | Ditambah nama dan nomor HP orang tua atau wali                                                                   |
| Pemilik kos                | Data usaha kos dan tagihan langganannya                                                                          |

KTP, tanggal lahir, dan lokasi tidak diminta.

## Untuk apa

Mengelola sewa, mengirim pengingat dan kabar, menjaga keamanan akun, serta menagih langganan. Data tidak dijual dan tidak dipakai untuk iklan. [Konsultan: tetapkan dasar pemrosesan untuk setiap tujuan.]

## Siapa yang bisa melihat

- Pemilik kos, dan penjaga di properti tempatnya bertugas.
- Penghuni hanya melihat datanya sendiri.
- Tim Tom Kos hanya setelah pemilik kos memberi izin, paling lama 3 hari. Setiap halaman yang dibuka tercatat dan bisa dibaca pemilik kos.

## Layanan yang kami pakai

| Layanan                | Untuk apa                                         | Catatan                                                                                                                                                        |
| ---------------------- | ------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Vercel                 | Menjalankan aplikasi, menyimpan foto dan cadangan | Aplikasi berjalan di Singapura. [Pastikan lokasi berkas.]                                                                                                      |
| Neon                   | Database                                          | [Pastikan lokasi.]                                                                                                                                             |
| Google Gemini          | Menjawab pertanyaan di Asisten                    | Hanya bila pemilik kos menyalakannya. Nama penghuni disamarkan                                                                                                 |
| Midtrans               | Pembayaran online                                 | Hanya bila pemilik kos menyalakannya. Kami mengirim jumlah dan nomor kamar, tanpa nama. Data yang diisi penghuni di halaman Midtrans diatur kebijakan Midtrans |
| Resend                 | Email                                             | Belum dipakai                                                                                                                                                  |
| Google, Apple, Mozilla | Mengantar pemberitahuan ke perangkat              | Hanya bila pemberitahuan dinyalakan                                                                                                                            |

[Konsultan: transfer data ke luar negeri dan persetujuannya. Selama masa uji Gemini memakai versi gratis, yang isinya bisa dipakai dan dibaca Google. Versi berbayar wajib dipakai sebelum ada penghuni asli.]

## Berapa lama

- Data kos disimpan selama kosnya memakai Tom Kos. Setelah ditutup, datanya dihapus 30 hari kemudian.
- Catatan pembayaran tetap di pembukuan kos, tanpa nama setelah data penghuninya dihapus. [Konsultan: masa simpan menurut aturan pajak.]
- Cadangan disimpan 30 hari, lalu terhapus sendiri.

## Hak Anda

Di halaman Akun Anda bisa mengubah data, mengunduh salinannya, dan menghapus akun. Data sewa yang disimpan pemilik kos diminta kepada pemilik kos. Saat Anda menghapus akun, permintaan itu terkirim dengan sendirinya. [Konsultan: batas waktu menjawab, dan jalur bila pemilik kos tidak menjawab.]

## Keamanan dan kebocoran

Data setiap kos dipisahkan di database, sambungan dienkripsi, dan verifikasi dua langkah tersedia untuk semua akun. Bila terjadi kebocoran, kami memberi tahu Anda secara tertulis paling lambat 3 × 24 jam.

## Perubahan

Perubahan penting dikabarkan lewat aplikasi sebelum berlaku. Versi ini: [tanggal].
