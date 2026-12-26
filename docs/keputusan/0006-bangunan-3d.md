# 0006: Bangunan 3D

Tanggal: 26 Desember 2026 · Status: berlaku

## Tanpa rute API baru

Bangunan digambar dari `GET /properti/{id}`, jawaban yang sama dengan yang dipakai halaman Kamar. Karena sumbernya satu, perubahan kamar langsung terlihat di bangunan. Konsep semula menyebut rute API tersendiri untuk 3D. Saat penghuni boleh melihat bangunan di Sprint 4, server menyaring isinya untuk peran itu.

## Yang dibuka tercatat di alamat

`/kos/{kos}/properti/{properti}/bangunan?lantai=2`, `?kamar={id}`, dan `?kamar={id}&barang=kasur`. Alamat ini bisa dibagikan dan tombol kembali berfungsi. Penerimanya tetap harus masuk dan punya akses. Setelah masuk, ia sampai di tempat yang sama. Isi alamat yang tidak cocok diabaikan.

## Gambar dan daftar selalu berpasangan

Daftar di samping gambar berisi semua pilihan yang ada di gambar, dan bisa dipakai dengan papan ketik serta pembaca layar. Karena itu gambar 3D, labelnya, dan denah 2D disembunyikan dari pembaca layar supaya tidak terbaca dua kali.

Denah 2D dipakai otomatis bila browser tidak punya WebGL 2, bila berkas 3D gagal diunduh, atau bila 3D berhenti di tengah jalan. Pengguna juga bisa memilihnya sendiri.

## Penyusunan perabot

Aturannya ada di `apps/web/lib/tata.ts`, dipakai bersama oleh 3D dan 2D. Ujinya mencoba setiap ukuran yang diizinkan per 10 cm, setiap gabungan barang, dan setiap susunan simulasi: lebih dari 600.000 tataan. Barang yang tidak punya tempat tidak digambar, dan namanya disebutkan di halaman.

Barang di dinding (AC, kipas, lampu) boleh berada di atas barang lantai, misalnya AC di atas kasur.

## Simulasi

Simulasi hanya terjadi di browser dan tidak disimpan. Modal dan tambahan sewanya adalah angka contoh yang bisa diganti. Hanya pengguna yang boleh melihat harga yang mendapatkannya.

Sebelum kontrak ada di Sprint 4, aplikasi belum tahu kamar mana yang kosong. Sampai saat itu simulasi tersedia untuk semua kamar, dan bangunan belum memakai warna status.

## Kinerja

- Dinding satu lantai menjadi satu geometri, dan perabot sejenis di satu lantai digambar dengan satu perintah. 100 kamar yang terisi lengkap membutuhkan 56 perintah gambar dan sekitar 210.000 segitiga. Uji browser menjaga jumlah perintahnya tetap di bawah 130.
- Gambar hanya dihitung saat ada perubahan, supaya baterai awet.
- Bila gerakan kamera di bawah 30 gambar per detik, bayangan dimatikan dan ketajamannya diturunkan.
- three.js hanya diunduh saat bangunan dibuka.

Hasil ukur di halaman `/uji-3d`, versi production:

| Perangkat                                           | Gambar per detik |
| --------------------------------------------------- | ---------------- |
| Mac, layar seukuran Pixel 7                         | 60               |
| Mac yang sama, prosesornya diperlambat 4 dan 6 kali | 60               |
| HP Android pemilik, 26 Desember 2026                | 60               |

Memperlambat prosesor tidak memperlambat kartu grafis, jadi angka di Mac tidak mewakili ponsel. Yang membuktikan target 30 adalah hasil di HP: 56 perintah gambar, tanpa gambar terlambat, mode penuh. `/uji-3d` bisa dibuka tanpa masuk dan tidak memakai data siapa pun, supaya bisa dicoba di ponsel mana saja.
