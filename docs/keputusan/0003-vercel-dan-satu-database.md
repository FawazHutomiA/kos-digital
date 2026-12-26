# 0003: Vercel dan satu database production

Tanggal: 26 Desember 2026 · Status: berlaku

## Web dan API berjalan di satu proyek Vercel

`vercel.json` membagi satu domain: `/api` ke API Rust dalam container, sisanya ke Next.js. Keduanya di Singapura (`sin1`), wilayah Vercel yang terdekat dengan Jakarta. Fitur _Services_ dan _Container Runtime_ masih beta. Bila bermasalah, API tetap bisa dipindah ke server mana pun yang menjalankan container, tanpa mengubah kodenya.

## Hanya ada satu database, yaitu production

Tidak ada database lokal maupun database pengembangan. Aplikasi di komputer pengembang membaca dan menulis data yang sama dengan pengguna. Risikonya nyata: satu kesalahan saat mengembangkan langsung mengenai data pelanggan. Pengamannya:

1. **Uji otomatis tidak menyentuh production.** Uji yang membutuhkan database berjalan di CI pada PostgreSQL sementara. Uji browser menolak berjalan bila `DATABASE_URL` bukan komputer yang sama.
2. **Migrasi adalah perintah terpisah.** `pnpm db:migrasi` menampilkan server dan daftar perubahan, lalu meminta konfirmasi. `pnpm dev` hanya memeriksa dan berhenti bila struktur tabel belum sesuai.
3. **Ada titik pemulihan.** Perintah migrasi mencatat waktunya. Neon paket Free bisa memulihkan sampai 6 jam ke belakang, paket Launch sampai 7 hari. Di luar itu ada cadangan harian selama 30 hari.
4. **Data percobaan masuk ke organisasi "Kos Demo"**, dibuat di Sprint 1 bersama tabel organisasi.

Alamat database disimpan di `.env`, yang diabaikan Git. Uji SQLx ikut membaca file itu, jadi `.cargo/config.toml` mengisi `DATABASE_URL` dengan alamat buntu untuk semua perintah `cargo`. Uji di komputer gagal tersambung, bukan masuk ke production.

## Pekerjaan latar dijalankan oleh jadwal

API di Vercel tidur saat tidak dipakai, jadi tidak ada worker yang menyala terus. Vercel Schedules memanggil `/api/v1/cron/harian` setiap pukul 01.00 WIB, lalu antrean dikerjakan sampai habis. Alamat itu hanya menerima panggilan dengan `CRON_SECRET`.

Paket Hobby mengizinkan jadwal paling sering setiap 15 menit, dengan pergeseran sampai 15 menit. Itu cukup untuk tagihan dan pengingat harian. Cron Jobs tidak dipakai karena sudah dinyatakan usang oleh Vercel. Schedules masih beta.

## Batas yang perlu diingat

- Paket Hobby hanya untuk pemakaian pribadi yang tidak komersial. Pindah ke Pro sebelum ada pelanggan yang membayar.
- Ukuran permintaan paling besar 4,5 MB. Foto bukti transfer dikecilkan di browser lebih dulu, sehingga tetap bisa lewat API yang memeriksa hak aksesnya. Lihat [catatan 0008](0008-tagihan-dan-pembayaran.md).
