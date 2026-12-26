# 0002: Keputusan fondasi

Tanggal: 26 Desember 2026 · Status: berlaku

## Query diperiksa oleh uji, bukan saat kompilasi

Makro `query!` milik SQLx membutuhkan database menyala saat build atau berkas data tambahan yang harus terus diperbarui. Kami memakai query biasa, dan setiap query wajib punya uji terhadap PostgreSQL sungguhan lewat `#[sqlx::test]`. Setiap uji mendapat database sendiri yang kosong.

Karena itu testcontainers tidak dipakai: uji cukup memakai database dari `compose.yaml`.

## Hanya database dan penyimpanan file yang berjalan di Docker

API, worker, dan web berjalan langsung di komputer. Ini menghemat memori dan membuat build ulang lebih cepat.

## Penyimpanan file lokal memakai versitygw

Versitygw menyediakan antarmuka S3 di atas folder biasa dan berukuran kecil. Kode aplikasi hanya mengenal S3, jadi layanan di server bisa berbeda. Kliennya ditambahkan di Sprint 5, saat unggah bukti transfer dibuat.

## Bentuk kesalahan API selalu sama

Setiap kegagalan berisi `kode` untuk program dan `pesan` berbahasa Indonesia untuk pengguna. Penyebab teknis hanya masuk log, bersama `x-request-id`.

## Versi pustaka

Semua versi web ditulis tepat, dan pnpm menolak versi yang dirilis kurang dari sehari. Tujuannya mengurangi risiko paket yang disusupi. Akibatnya TanStack Query memakai 5.108.9, bukan 5.108.10 yang baru terbit sehari sebelumnya.

## File lock tidak disimpan di repositori

`pnpm-lock.yaml`, `package-lock.json`, `yarn.lock`, dan `Cargo.lock` diabaikan Git. Setiap komputer dan CI membuatnya sendiri saat memasang pustaka.

Akibatnya, versi pustaka turunan bisa berbeda antara komputer, CI, dan server. Penahannya: versi pustaka web ditulis tepat di `package.json`, versi yang baru dirilis kurang dari sehari ditolak, dan CI memeriksa celah keamanan setiap kali berjalan. Bila build tiba-tiba gagal tanpa perubahan kode, periksa dulu pustaka turunan yang baru dirilis.

## Yang sengaja ditunda

`crates/ai` dibuat di Sprint 9 dan Serwist dipasang di Sprint 7 bersama PWA, supaya tidak ada kode kosong yang harus dirawat.
