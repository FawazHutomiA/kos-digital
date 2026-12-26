# Kos Digital

Sistem pengelolaan kos berbasis AI dengan tampilan kamar 3D, dibuat sebagai SaaS untuk pemilik, penjaga, dan penghuni kos.

- [Konsep produk](docs/KONSEP.md)
- [Rencana sprint](docs/SPRINT.md)
- [Catatan keputusan](docs/keputusan/)

## Persiapan

Pasang empat hal ini sekali saja:

1. [Docker Desktop](https://docs.docker.com/get-started/get-docker/), lalu jalankan aplikasinya.
2. [Rust lewat rustup](https://rustup.rs). Versi yang tepat dipasang otomatis saat pertama kali build. Di macOS, jalankan juga `xcode-select --install`.
3. [Node.js 26](https://nodejs.org). Bila memakai nvm: `nvm install` di folder ini.
4. pnpm:

   ```bash
   npm install --global pnpm@12.30.1
   ```

## Menjalankan

Pasang pustaka web:

```bash
pnpm install
```

Jalankan semuanya:

```bash
pnpm dev
```

Buka <http://localhost:3100>. Perintah itu membuat `.env`, menyalakan database dan penyimpanan file di Docker, menjalankan migrasi, lalu menjalankan API, worker, dan web. Build pertama perlu beberapa menit. Tekan `Ctrl+C` untuk berhenti.

Database dan penyimpanan file tetap menyala setelah itu. Untuk mematikannya tanpa menghapus data:

```bash
docker compose stop
```

| Alamat                                | Isi                           |
| ------------------------------------- | ----------------------------- |
| <http://localhost:3100>               | Web                           |
| <http://localhost:3100/gaya>          | Dasar desain (hanya di lokal) |
| <http://localhost:3100/api/v1/status> | API, lewat domain yang sama   |
| `127.0.0.1:5433`                      | PostgreSQL                    |
| `127.0.0.1:7070`                      | Penyimpanan file (S3)         |

## Mengubah API

Tipe data di frontend dibuat dari kode Rust. Setelah mengubah API, perbarui kliennya dan simpan hasilnya bersama perubahan Anda:

```bash
pnpm api:klien
```

CI gagal bila langkah ini terlewat.

## Memeriksa sebelum menyimpan perubahan

Format, lint, tipe, uji, dan build (database harus menyala):

```bash
pnpm periksa
```

Uji di browser perlu Chromium milik Playwright, dipasang sekali:

```bash
pnpm --filter @kos/web exec playwright install chromium
```

```bash
pnpm --filter @kos/web e2e
```

## Isi folder

| Folder           | Isi                                      |
| ---------------- | ---------------------------------------- |
| `apps/web`       | Next.js, hanya tampilan                  |
| `crates/domain`  | Aturan bisnis tanpa database             |
| `crates/db`      | Query dan migrasi                        |
| `crates/api`     | API dan spesifikasi OpenAPI              |
| `crates/worker`  | Pekerjaan di belakang layar              |
| `alat/klien-api` | Pembuat klien API untuk web              |
| `scripts`        | Perintah `pnpm` di atas                  |
| `prototipe`      | Prototipe 3D awal, acuan sampai Sprint 6 |
