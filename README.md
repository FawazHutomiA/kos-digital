# Tom Kos

Sistem pengelolaan kos berbasis AI dengan tampilan kamar 3D, dibuat sebagai SaaS untuk pemilik, penjaga, dan penghuni kos.

- [Konsep produk](docs/KONSEP.md)
- [Rencana sprint](docs/SPRINT.md)
- [Catatan keputusan](docs/keputusan/)

## Persiapan

Pasang tiga hal ini sekali saja:

1. [Rust lewat rustup](https://rustup.rs). Versi yang tepat dipasang otomatis saat pertama kali build. Di macOS, jalankan juga `xcode-select --install`.
2. [Node.js 26](https://nodejs.org). Bila memakai nvm: `nvm install` di folder ini.
3. pnpm:

   ```bash
   npm install --global pnpm@12.30.1
   ```

## Menjalankan

Pasang pustaka web:

```bash
pnpm install
```

Salin `.env.example` menjadi `.env`, lalu isi `DATABASE_URL` dari Vercel → Storage. File itu diabaikan Git.

> **Ini database production.** Tidak ada database lain. Semua yang Anda simpan lewat aplikasi di komputer ini langsung terlihat oleh pengguna.

Jalankan API dan web:

```bash
pnpm dev
```

Buka <http://localhost:3100>. Build pertama perlu beberapa menit. Tekan `Ctrl+C` untuk berhenti.

| Alamat                                | Isi                           |
| ------------------------------------- | ----------------------------- |
| <http://localhost:3100>               | Web                           |
| <http://localhost:3100/status>        | Status sistem                 |
| <http://localhost:3100/gaya>          | Dasar desain (hanya di lokal) |
| <http://localhost:3100/uji-3d>        | Uji kelancaran 3D, 100 kamar  |
| <http://localhost:3100/api/v1/status> | API, lewat domain yang sama   |

## Mengubah struktur tabel

Tambahkan file SQL di `crates/db/migrations`, lalu:

```bash
pnpm db:migrasi
```

Perintah itu menampilkan perubahannya, meminta konfirmasi, dan mencatat waktu untuk pemulihan lewat Neon. Jalankan sebelum push, dan pastikan versi aplikasi yang sedang online tetap bisa memakai tabel yang baru.

## Merilis

Setiap push ke `main` dirilis otomatis oleh Vercel. Variabel yang harus ada di proyek Vercel:

| Variabel                | Asal                                                                                                                                                |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DATABASE_URL`          | Terisi otomatis dari Neon                                                                                                                           |
| `CRON_SECRET`           | Teks acak minimal 16 karakter, dibuat sekali                                                                                                        |
| `BLOB_READ_WRITE_TOKEN` | Vercel → Storage → Blob, untuk bukti transfer, foto, nota, dan cadangan. Pilih "Add a read-write token env var" saat menyambungkannya               |
| `RESEND_API_KEY`        | Resend → API Keys, dengan izin kirim saja. Boleh kosong, lalu email mati                                                                            |
| `EMAIL_DARI`            | Pengirim email, misalnya `Tom Kos <kabar@domain-anda.id>`. Domainnya harus sudah diverifikasi di Resend                                             |
| `KUNCI_PEMBAYARAN`      | Hasil `openssl rand -hex 32`, dibuat sekali dan jangan diganti. Mengunci server key Midtrans milik owner. Boleh kosong, lalu pembayaran online mati |
| `ALAMAT_WEB`            | Alamat aplikasi untuk tautan di email dan untuk kembali dari Midtrans. Bawaannya `https://tom-kos.vercel.app`                                       |

## Memulihkan cadangan

Database dicadangkan setiap hari dan disimpan 30 hari. Isinya data semua pelanggan, jadi jangan simpan di Git atau kirim lewat chat.

1. Unduh berkasnya dari Vercel → Storage → Blob → folder `cadangan`.
2. Buat database PostgreSQL 18 yang kosong, lalu isi `DATABASE_URL_TUJUAN` di terminal dengan alamatnya. Perintah di bawah menolak database yang sudah berisi.
3. Jalankan, dengan `pg_restore` versi 18 terpasang:

   ```bash
   cargo run -p kos-api -- pulihkan cadangan.dump
   ```

Setelah selesai, periksa hasilnya sebelum mengganti `DATABASE_URL` di Vercel. Untuk kembali ke jam tertentu dan langkah saat ada gangguan, lihat [panduan insiden](docs/PANDUAN-INSIDEN.md).

## Owner lupa kata sandi

Pastikan dulu pemintanya memang pemilik akun, lalu buat tautan sekali pakai dan kirimkan kepadanya:

```bash
pnpm akun:tautan-sandi nama@contoh.com
```

Penjaga dan penghuni cukup meminta tautan kepada owner kosnya. Tautan ini tidak melewati verifikasi dua langkah. Bila orangnya juga kehilangan HP dan semua kode cadangannya:

```bash
pnpm akun:lepas-dua-langkah nama@contoh.com
```

## Admin platform

Admin mengesahkan pembayaran langganan dan melihat daftar pelanggan di halaman `/admin`. Penunjukannya hanya bisa dari terminal, untuk akun yang sudah terdaftar:

```bash
pnpm akun:admin nama@contoh.com
```

Tambahkan `--cabut` untuk mencabutnya. Halaman `/admin` baru terbuka setelah akun itu menyalakan verifikasi dua langkah di halaman Akun.

## Angka pilot

Pemakaian setiap kos selama 30 hari terakhir. Perintah ini hanya membaca:

```bash
pnpm pilot
```

## Mengubah API

Tipe data di frontend dibuat dari kode Rust. Setelah mengubah API, perbarui kliennya dan simpan hasilnya bersama perubahan Anda:

```bash
pnpm api:klien
```

CI gagal bila langkah ini terlewat.

## Memeriksa sebelum menyimpan perubahan

Format, lint, tipe, uji, dan build:

```bash
pnpm periksa
```

Uji yang membutuhkan database, termasuk uji browser, hanya berjalan di CI pada database sementara. Dengan begitu uji tidak pernah menyentuh production.

## Uji beban

Berjalan di CI, dan menolak database selain yang sementara di komputer yang sama. Batasnya 95% permintaan di bawah 300 ms:

```bash
pnpm beban
```

## Isi folder

| Folder           | Isi                                                  |
| ---------------- | ---------------------------------------------------- |
| `apps/web`       | Next.js, hanya tampilan                              |
| `crates/domain`  | Aturan bisnis tanpa database                         |
| `crates/db`      | Query dan migrasi                                    |
| `crates/api`     | API dan spesifikasi OpenAPI                          |
| `crates/ai`      | Sambungan ke Gemini                                  |
| `crates/bayar`   | Sambungan ke Midtrans                                |
| `crates/kabar`   | Pengirim push dan email                              |
| `crates/worker`  | Pekerjaan di belakang layar dan cadangan             |
| `crates/berkas`  | Penyimpanan bukti transfer, foto, nota, dan cadangan |
| `alat/klien-api` | Pembuat klien API untuk web                          |
| `scripts`        | Perintah `pnpm` di atas                              |
| `prototipe`      | Prototipe 3D awal, acuan sampai Sprint 6             |
