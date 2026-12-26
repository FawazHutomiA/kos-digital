# 0004: Akun dan hak akses

Tanggal: 26 Desember 2026 · Status: berlaku

## Pemisahan data tidak bergantung pada pengguna database

Pengguna database dari Neon bisa melewati Row-Level Security. Karena itu data pelanggan hanya dibaca lewat `Ruang` di `crates/db/src/ruang.rs`: sebuah transaksi yang berpindah ke peran `kos_aplikasi` dan menetapkan organisasinya. Peran itu tunduk pada RLS dan hanya punya izin yang diperlukan. Query tanpa filter organisasi di dalamnya tidak mengembalikan data pelanggan lain.

Pemilik tabel hanya dipakai saat organisasi belum diketahui: daftar, masuk, dan menerima undangan. Semua query itu ada di `crates/db/src/akun.rs` dan `percobaan.rs`.

## Setiap rute wajib punya uji hak akses

`crates/api/tests/hak_akses.rs` membaca daftar rute dari OpenAPI. Rute baru yang belum didaftarkan di sana menggagalkan CI.

## Sesi disimpan di database

Browser menyimpan token acak di cookie `HttpOnly`, database hanya menyimpan sidiknya. Mencabut akses menghapus sesi saat itu juga. Hal ini tidak mungkin dengan token yang berlaku sendiri seperti JWT. Sesi berakhir setelah 30 hari.

## Token tidak pernah masuk ke log server

Token undangan dan kata sandi baru diletakkan setelah `#` di alamat. Browser tidak mengirim bagian itu ke server, jadi token tidak tercatat di log. Undangan berlaku 3 hari dan tautan kata sandi 1 hari, masing-masing satu kali pakai.

## Lupa kata sandi tanpa email

Belum ada domain dan penyedia pengiriman email. Sampai ada:

- Penjaga dan penghuni meminta tautan kepada owner. Owner hanya bisa membuatnya untuk akun yang tidak dipakai di organisasi lain, supaya owner satu kos tidak bisa mengambil alih akun yang juga dipakai di kos lain.
- Owner meminta kepada admin platform, yang menjalankan `pnpm akun:tautan-sandi`. Admin harus memastikan dulu bahwa pemintanya memang pemilik akun.

Alamat email juga belum diverifikasi saat mendaftar.

## Pembatasan percobaan

Per 15 menit: 5 kali masuk per akun dari satu alamat IP, 50 per akun, dan 30 per alamat IP. Pembuatan akun dan penggantian kata sandi dibatasi 20 per alamat IP.

## Penjaga tidak melihat nominal tagihan

Itu pilihan bawaan. Owner bisa mengizinkannya per penjaga di halaman Anggota. Sejak Sprint 2 izin yang sama juga mengatur harga sewa, dan nanti berlaku untuk tagihan di Sprint 5.
