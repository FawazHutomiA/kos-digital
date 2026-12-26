# 0001: Hasil uji versi

Tanggal: 26 Desember 2026 · Status: berlaku

Konsep bagian 8 mencatat lima risiko karena semua teknologi memakai versi terbaru. Kelimanya diuji di Sprint 0.

| Risiko                         | Hasil                         | Keputusan                                         |
| ------------------------------ | ----------------------------- | ------------------------------------------------- |
| PostgreSQL 19                  | Cocok                         | Dipakai. Layanan terkelola di Jakarta belum dicek |
| React Three Fiber dan React    | Cocok dengan React 19.3.1     | React ditahan di bawah 19.4                       |
| TypeScript 7 dan generator API | **Generator gagal**           | Generator dipisah dan memakai TypeScript 6.0.3    |
| Push notification              | `web-push-native` 0.6.0 cocok | Menggantikan `web-push` di Sprint 7               |
| SQLx dan jiff                  | Cocok lewat `jiff-sqlx`       | Dipakai, cadangan `time` tidak diperlukan         |

## Yang diuji

- **PostgreSQL 19.0:** migrasi, query, dan antrean Apalis berjalan. Sebelum memilih server di Sprint 13, dukungan versi 19 harus dicek. Bila tidak ada, pakai PostgreSQL 18 dan ulangi semua uji.
- **React Three Fiber 9.8.2, Drei 10.7.9, three 0.188.0:** satu kamar tergambar dan bisa diklik di ukuran desktop dan HP. Uji ini menetap di `apps/web/e2e`.
- **TypeScript 7.1.2:** Next.js 16.5.3 berhasil memeriksa tipe dan membuat build. Hey API openapi-ts 0.99.0 berhenti dengan `Cannot read properties of undefined (reading 'AnyKeyword')` karena membutuhkan pustaka kompilator yang tidak lagi disediakan TypeScript 7. Generator kini ada di `alat/klien-api` dengan TypeScript 6. Kode yang dihasilkan tetap diperiksa TypeScript 7.
- **web-push-native 0.6.0:** pesan yang dienkripsi di Rust dibuka oleh program Node.js terpisah yang ditulis dari standar RFC 8291. Isinya utuh dan tanda tangan VAPID sah. Pengiriman ke layanan push sungguhan belum diuji dan masuk Sprint 7.
- **jiff 1.1.1 dengan SQLx 0.9.1:** tanggal, termasuk 29 Februari, tersimpan dan terbaca sama. `utoipa` belum mengenal jiff 1, jadi tipenya ditulis manual di struktur API.

## Kapan ditinjau lagi

- React Three Fiber mendukung React 19.4: batas versi React dilepas.
- openapi-ts mendukung TypeScript 7: `alat/klien-api` bisa digabung kembali.
