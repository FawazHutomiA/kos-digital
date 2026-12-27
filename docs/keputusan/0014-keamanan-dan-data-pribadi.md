# 0014: Keamanan dan data pribadi

Tanggal: 27 Desember 2026 · Status: berlaku setelah dirilis

## Hasil peninjauan keamanan

Peninjauan dilakukan sendiri lewat pembacaan kode, bukan oleh penguji dari luar. Tidak ditemukan jalan untuk membuka data pelanggan lain.

| Temuan                                                                | Tingkat | Tindakan                                              |
| --------------------------------------------------------------------- | ------- | ----------------------------------------------------- |
| Halaman admin hanya dijaga kata sandi                                 | Tinggi  | Verifikasi dua langkah wajib                          |
| Halaman web tanpa aturan isi (CSP) dan pelindung lain                 | Sedang  | Ditambahkan di `next.config.ts`                       |
| Pengguna yang masuk tidak bisa mengganti kata sandinya                | Sedang  | Ada di halaman Akun                                   |
| Data pribadi tidak bisa disalin, dibetulkan, atau dihapus             | Sedang  | Ada di halaman Akun dan halaman penghuni              |
| Versi lengkap database terlihat umum                                  | Rendah  | Hanya angka utamanya                                  |
| Isi berkas bisa tertinggal bila penghapusannya gagal di tengah        | Rendah  | Isi dihapus dulu, baru catatannya                     |
| Alamat email belum dibuktikan                                         | Rendah  | Ditunda, lihat CATATAN                                |
| Cadangan ada di akun Vercel yang sama                                 | Rendah  | Menunggu akun penyimpanan kedua                       |
| Rahasia autentikator dan kunci push tersimpan tanpa enkripsi tambahan | Rendah  | Diterima. Neon sudah mengenkripsi penyimpanannya      |
| Tidak ada batas permintaan umum untuk pengguna yang sudah masuk       | Rendah  | Diterima. Masuk, kode, kata sandi, dan AI sudah punya |

CSP masih mengizinkan skrip di dalam halaman, karena Next.js menulisnya di halaman yang disiapkan lebih dulu. Skrip dari domain lain tetap ditolak.

## Verifikasi dua langkah

- Memakai TOTP, yaitu kode enam angka dari aplikasi autentikator. Tidak ada kode lewat SMS atau email.
- Setiap kode hanya berlaku sekali. Lima kode salah dalam 15 menit menutup percobaan berikutnya.
- Ada sepuluh kode cadangan yang disimpan sebagai hash dan hanya ditampilkan sekali.
- Menyalakannya mengeluarkan semua perangkat lain.
- Tautan kata sandi baru tidak melewatinya. Yang kehilangan HP dan kode cadangan harus menghubungi admin, lalu dilepas dengan `pnpm akun:lepas-dua-langkah`.
- Admin tanpa verifikasi ini tidak bisa membuka konsol maupun kos yang mengizinkan bantuan, dan tidak bisa mematikannya.

## Menghapus data pribadi

- **Akun:** pemiliknya menghapus sendiri. Nama dan kontaknya dikosongkan, bukan barisnya, karena riwayat kos menunjuk ke sana. Owner tunggal harus menutup kosnya dulu.
- **Data penghuni:** dipegang kos, jadi owner yang menghapusnya setelah kontrak selesai. Bila penghuni menghapus akunnya, owner mendapat permintaan di kotak masuk. Jumlah uang tetap ada tanpa nama. Bukti transfer dihapus jadwal harian berikutnya.
- **Batasnya:** nama yang ditulis bebas di tempat lain, misalnya di isi keluhan atau pengumuman, tidak ikut dicari. Permintaan yang tidak ditindaklanjuti owner tidak dipaksa.
- **Kos:** owner menjadwalkan penutupan, dan semua datanya dihapus 30 hari kemudian. Sampai hari itu bisa dibatalkan. Yang tersisa hanya tagihan langganan Tom Kos sendiri, tanpa nama kosnya.
- **Cadangan:** masih memuat data lama paling lama 30 hari. Bila cadangan lama dipulihkan, penghapusan sesudahnya harus diulang. Langkahnya ada di panduan insiden.
- Uji otomatis gagal bila ada tabel baru yang belum didaftarkan untuk dihapus.

## Target mutu

Diukur 27 Desember 2026 di komputer pengembangan, kecuali disebut lain.

| Hal              | Target      | Hasil                                                                                       |
| ---------------- | ----------- | ------------------------------------------------------------------------------------------- |
| Isi utama tampil | 2,5 detik   | 1,2–2,0 detik, dengan jaringan 1,6 Mbps dan prosesor diperlambat 4 kali                     |
| Respons API, 95% | 300 ms      | 14 ms pada 20 pengguna bersamaan. Jarak ke Neon belum termasuk                              |
| 3D 100 kamar     | 30 fps      | 60 fps di HP Anda, diukur di Sprint 3                                                       |
| Ketersediaan     | 99,5%       | Belum terukur. Pemantauannya baru mulai setelah dirilis                                     |
| Kehilangan data  | 15 menit    | **Belum tercapai.** Neon gratis hanya menjangkau 6 jam terakhir, selebihnya cadangan harian |
| Pemulihan        | 4 jam       | Di bawah 1 menit untuk 3.000 kamar pada database lokal. Di Neon belum dilatih               |
| Aksesibilitas    | WCAG 2.2 AA | Pemeriksaan otomatis tidak menemukan pelanggaran. Pembaca layar sungguhan belum dicoba      |

## Pemantauan

GitHub memeriksa production setiap 15 menit, dan pemeriksaan database dilakukan sekali sejam supaya kuota Neon gratis tidak habis. Kegagalan dikirim ke email pemilik repositori. Jadwal GitHub bisa terlambat, dan berhenti bila repositori tidak berubah 60 hari.
