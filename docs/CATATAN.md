# Catatan yang ditunda

Hal yang sudah diketahui tetapi sengaja belum dikerjakan. Daftar ini dibuka lagi sebelum Gerbang A dan Gerbang B. Yang sudah beres dihapus dari sini.

## Sebelum pilot (Gerbang A)

### Dikerjakan Anda

- Uji di HP Android dan iPhone sungguhan: pasang ke layar utama, notifikasi push, kamera untuk bukti bayar, dan kelancaran 3D.
- Buat akun Resend, lalu isi `RESEND_API_KEY` dan `EMAIL_DARI` di Vercel. Sebelum itu email mati.
- Perjanjian data dan kebijakan privasi, diperiksa ahli hukum. Drafnya ada di folder [hukum](hukum/).
- Coba pembayaran online: daftar di Midtrans, sambungkan server key dari Sandbox di Tagihan → Atur pembayaran online, lalu tekan "Coba bayar". Setelah itu ulangi dengan akun aslinya dan jumlah kecil.
- Coba impor dengan file asli dari Excel atau Google Sheets.
- Lihat halaman Laporan dan Impor di production setelah masuk sebagai owner.

- **Sebelum ada penghuni asli:** ganti `GEMINI_API_KEY` dengan kunci dari proyek Google yang penagihannya aktif, lalu isi `GEMINI_BERBAYAR=ya` di Vercel. Selama masa uji dipakai versi gratis, yang isinya dipakai dan bisa dibaca Google.

### Dikerjakan di kode

- Verifikasi alamat email, juga saat diganti di halaman Akun. Sekarang salah ketik alamat bisa mengirim kabar ke orang lain.
- Uji pemulihan dari cadangan production.

## Sebelum rilis berbayar (Gerbang B)

- Setujui atau ubah harga paket. Angkanya masih usulan awal dari KONSEP bagian 7.
- Tunjuk akun Anda sebagai admin dengan `pnpm akun:admin`, lalu isi rekening tujuan di halaman Admin. Sebelum diisi, langganan berbayar tertutup dan masa berlaku kos diperpanjang sendiri.
- Nyalakan verifikasi dua langkah di akun admin Anda. Tanpa itu halaman Admin tertutup.
- Naikkan Neon ke paket berbayar. Versi gratis hanya bisa kembali ke 6 jam terakhir, sedangkan target rilis berbayar adalah kehilangan data paling lama 15 menit.
- Kamar yang ditambah di tengah masa berlaku baru ditagih di pembayaran berikutnya.
- Unduhan semua data belum memuat foto dan bukti transfer.
- Vercel Hobby harus menjadi Pro sebelum ada pelanggan yang membayar.
- Cadangan masih disimpan di akun Vercel yang sama dengan aplikasinya. Tempat kedua membutuhkan akun penyimpanan lain dari Anda.
- Latihan pemulihan di Neon sungguhan, dengan langkah di [panduan insiden](PANDUAN-INSIDEN.md).

- Penghuni di bawah 18 tahun dan asisten AI, karena ketentuan Google mensyaratkan 18 tahun ke atas. Bahas dengan ahli hukum.

## Kapan saja

- Biaya Midtrans belum tercatat, jadi laporan memuat jumlah sebelum dipotong. Sementara ini owner mencatatnya sebagai pengeluaran.
- Folder `prototipe/` sudah boleh dipensiunkan, karena janjinya hanya disimpan sampai Sprint 6. Dihapus hanya jika Anda setuju.
