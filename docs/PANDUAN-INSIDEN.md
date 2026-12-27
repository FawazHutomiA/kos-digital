# Panduan insiden

Dibuka saat Tom Kos terganggu atau ada dugaan data bocor. Kerjakan dari atas.

## 1. Lihat apa yang rusak

1. Buka <https://tom-kos.vercel.app/status>. Halaman itu menunjukkan database, jadwal harian, cadangan, dan pengingat.
2. Bila halamannya tidak terbuka, periksa Vercel → Deployments dan Logs, lalu <https://www.vercel-status.com> dan <https://neonstatus.com>.
3. Catat jam mulai dan apa yang terlihat. Catatan ini dibutuhkan untuk pemberitahuan.

| Gejala                                      | Tindakan pertama                                           |
| ------------------------------------------- | ---------------------------------------------------------- |
| Rusak setelah rilis baru                    | Vercel → Deployments → rilis sebelumnya → Instant Rollback |
| "Layanan sedang terganggu" di semua kos     | Periksa kuota dan keadaan database di Neon                 |
| Jadwal harian atau cadangan berhenti        | Vercel → Settings → Cron Jobs, lalu baca lognya            |
| Data terhapus atau berubah karena kesalahan | Bagian 2, dan jangan menulis data baru dulu                |
| Data dibuka orang yang tidak berhak         | Bagian 3                                                   |

Tabel baru selalu cocok dengan versi aplikasi sebelumnya, jadi rollback tidak membutuhkan perubahan database. Pengecualiannya versi sebelum Sprint 11: versi itu gagal membuka kos yang pernah menghapus data penghuni.

## 2. Memulihkan data

Pilih yang pertama bisa dipakai.

### Kembali ke jam tertentu lewat Neon

Berlaku untuk 6 jam terakhir di paket gratis, sampai 7 hari di Launch, dan 30 hari di Scale.

1. Catat jam terakhir saat datanya masih benar. Setiap migrasi mencetak jam ini di terminal.
2. **Coba dulu tanpa menyentuh production:** Neon → Branches → New branch → pilih branch utama → "Branch data and schema from a past point in time", lalu isi jamnya. Periksa isinya di branch itu.
3. Bila benar: branch utama → Postgres database → Backup & Restore → From history → isi jam → Next → Restore. Neon menyimpan keadaan sebelumnya sebagai branch `…_old_…`.
4. Semua data yang masuk sesudah jam itu hilang dari branch utama. Ambil dari branch `…_old_…` bila masih diperlukan.

### Dari cadangan harian

Untuk kejadian yang lebih lama, sampai 30 hari. Langkahnya di [README](../README.md#memulihkan-cadangan).

### Setelah memulihkan

- Buka satu kos, lalu cocokkan jumlah kamar, penghuni, dan pembayaran terakhir.
- **Ulangi penghapusan data pribadi** yang terjadi setelah titik pemulihan. Akun dan penghuni yang dihapus terlihat di riwayat keadaan sebelumnya, dengan tindakan `akun_dihapus` dan `penghuni_dihapus`.
- Ganti kata sandi atau kunci yang mungkin ikut bocor.

## 3. Dugaan data bocor

1. **Hentikan dulu.** Ganti rahasia yang terkena di Vercel: `DATABASE_URL` lewat Neon, `CRON_SECRET`, `BLOB_READ_WRITE_TOKEN`, `GEMINI_API_KEY`, atau `RESEND_API_KEY`. Lalu deploy ulang.
2. **Simpan bukti.** Unduh log Vercel sebelum masa simpannya habis. Jangan menghapus apa pun.
3. **Tentukan cakupannya:** kos mana, data apa, sejak kapan, dan siapa yang membukanya.
4. **Beri tahu owner yang terkena dalam 24 jam.** Ini target Tom Kos sendiri.
5. **Pemberitahuan tertulis paling lambat 3 × 24 jam** kepada orang yang datanya terkena dan lembaga yang berwenang, menurut UU 27/2022 Pasal 46. Hubungi konsultan hukum pada jam pertama untuk memastikan isi dan tujuannya.

Isi pemberitahuan paling sedikit: data yang terungkap, kapan dan bagaimana terjadinya, serta penanganan dan pemulihannya.

> Pada [tanggal dan jam], kami menemukan bahwa [data apa] milik [siapa] dapat dibuka oleh [siapa]. Penyebabnya [sebab], dan sudah kami tutup pada [jam]. Yang perlu Anda lakukan sekarang: [langkah]. Pertanyaan bisa dikirim ke [kontak].

Bila `KUNCI_PEMBAYARAN` ikut terkena, menggantinya saja tidak cukup. Minta semua owner yang memakai pembayaran online mengganti server key di dasbor Midtrans, lalu menyambungkannya lagi. Setelah `KUNCI_PEMBAYARAN` diganti, server key lama tidak bisa dibaca, jadi pembayaran online berhenti sampai disambungkan lagi.

## 4. Setelah selesai

Tulis catatan singkat paling lambat seminggu kemudian: apa yang terjadi, berapa lama, siapa yang terkena, dan perubahan yang mencegahnya terulang.

## Latihan

Lakukan sebelum rilis berbayar, lalu setiap enam bulan. Kerjakan langkah 1 dan 2 dari bagian Neon, dan satu pemulihan dari cadangan harian ke database kosong. Batasnya 4 jam.

| Tanggal          | Yang dilatih                                                   | Lama             |
| ---------------- | -------------------------------------------------------------- | ---------------- |
| 27 Desember 2026 | Cadangan data tiruan 3.000 kamar ke database lokal yang kosong | Di bawah 1 menit |
