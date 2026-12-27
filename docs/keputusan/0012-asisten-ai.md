# 0012: Asisten AI

Tanggal: 27 Desember 2026 · Status: berlaku, model belum dipilih

## Tidak bisa mengubah dan tidak melihat lebih

- Setiap alat memanggil fungsi yang sama dengan layarnya, sebagai pengguna yang bertanya. Aturan peran dan pemisahan pelanggan tidak ditulis ulang untuk AI.
- Transaksinya dikunci dengan `SET TRANSACTION READ ONLY`, jadi PostgreSQL sendiri yang menolak perubahan. Dibuktikan di `crates/api/tests/asisten.rs`.
- Alat yang tidak tersedia untuk peran itu ditolak walaupun model tetap memanggilnya.
- Total dan selisih dihitung kode. Nominal di jawaban yang tidak ada di data ditandai di layar.

## Data yang dikirim

- Pertanyaan, percakapan yang sedang terbuka, dan data yang dibuka alat.
- Nama diganti sebutan seperti "penghuni kamar 102". Nomor HP dan email di teks bebas dihapus. Kartu di layar tetap memuat nama asli, karena tidak melewati AI.
- **Batasnya:** nama yang tidak boleh dilihat penanya tidak bisa dikenali. Contohnya penghuni yang menulis nama tetangganya di laporannya sendiri. Menggantinya dengan nomor kamar justru membocorkan kamar orang itu. Batas ini disebut di teks persetujuan.
- Isi percakapan tidak disimpan di server. `pemakaian_ai` hanya berisi jumlah token, biaya, model, dan peran.

## Persetujuan

AI mati sampai owner menyetujui teks di halaman Asisten. Bila data atau penerimanya berubah, naikkan nomor ketentuan di `crates/api/src/ai/mod.rs`, dan owner harus menyetujuinya lagi. Versi gratis punya nomor sendiri, jadi persetujuan untuk versi berbayar tidak berlaku untuknya. Pertanyaan cepat dijawab kode, jadi tetap ada walaupun AI mati.

## Gemini

- Memakai Interactions API lewat HTTP, karena belum ada pustaka Rust resmi. Semuanya ada di `crates/ai`.
- `store: false`, jadi Google tidak diminta menyimpan percakapannya. Langkahnya dikirim ulang utuh di setiap putaran.
- **Selama masa uji dipakai versi gratis,** atas keputusan pemilik produk pada 27 Desember 2026. Google memakai isinya untuk memperbaiki produk dan bisa meminta orang membacanya, jadi hanya untuk data contoh. Aplikasi menampilkan peringatan sampai `GEMINI_BERBAYAR=ya` diisi. **Sebelum ada penghuni asli, kuncinya harus dari proyek berbayar.**
- Versi gratis dibatasi 15 permintaan per menit untuk semua kos sekaligus. Selebihnya asisten menjawab sedang sibuk.
- Ketentuan Google menyebut pemakaian bisnis dan pengguna 18 tahun ke atas. Penghuni di bawah 18 tahun perlu dibahas dengan ahli hukum sebelum rilis berbayar.
- Bentuk pesannya sudah terbukti dengan Gemini yang asli. Uji otomatis tetap memakai server tiruan.

## Kuota sementara

100 pertanyaan per kos per bulan, 30 per orang per 24 jam, dan 6 per orang per menit. Yang gagal tanpa biaya tidak dihitung. Yang ditinggalkan di tengah jawaban tetap dihitung, karena biayanya sudah keluar. Kuota per paket menyusul di Sprint 10.

## Perkiraan biaya

Satu pertanyaan biasanya dua putaran. Permintaan contoh terukur 4.000 sampai 9.000 huruf per putaran, atau sekitar 5.500 token masuk per pertanyaan. Token keluar diperkirakan 1.000 termasuk berpikir. Kurs Rp18.440.

| Model                               | Per pertanyaan | Per 100 pertanyaan |
| ----------------------------------- | -------------- | ------------------ |
| Gemini 3.8 Flash sampai 31 Des 2026 | ± Rp145        | ± Rp14.500         |
| Gemini 3.8 Flash mulai 1 Jan 2027   | ± Rp291        | ± Rp29.100         |
| Gemini 3.5 Flash-Lite               | ± Rp77         | ± Rp7.700          |
| Gemini 4 Neon                       | ± Rp581        | ± Rp58.100         |

## Penilaian model

`crates/api/tests/soal/asisten.json` berisi 68 pertanyaan dari tiga peran, termasuk percobaan mengelabui AI. Kuncinya diambil dari data lewat alat yang sama, dan CI memeriksa bahwa setiap kunci memang ada.

Menilai Gemini yang asli **memakai uang**, jadi tidak pernah berjalan otomatis:

```bash
pnpm asisten:nilai --model gemini-3.8-flash --batas 1
```

Soalnya memakai data contoh, jadi kunci gratis juga boleh. Tambahkan `--gratis` supaya soalnya bergiliran dan menunggu batas per menit. Bila kuota hariannya habis, lanjutkan besok dengan `--mulai` dan nomor soal berikutnya.

Perintah ini hanya mau memakai database sementara di komputer yang sama dan berhenti setelah biayanya mencapai batas dalam dolar. Paling banyak tiga pertanyaan yang sudah berjalan bisa melewatinya.

### Hasil penilaian 27 Desember 2026

Memakai kunci gratis dan data contoh.

| Model                 | Dinilai    | Benar      | Angka cocok | Waktu     | Biaya bila berbayar   |
| --------------------- | ---------- | ---------- | ----------- | --------- | --------------------- |
| Gemini 3.5 Flash-Lite | 68 dari 68 | 65 (95,6%) | 29 dari 29  | 2,5 detik | ± Rp21 per pertanyaan |
| Gemini 3.8 Flash      | 1 dari 67  | 1          | 1 dari 1    | -         | belum cukup data      |

- Dua putaran sebelumnya 59 dari 67 dan 62 dari 68. Setelah masing-masing putaran, petunjuk, alat, dan beberapa kunci yang keliru diperbaiki. Karena soalnya sama, hasil untuk pertanyaan baru bisa lebih rendah.
- Tidak ada data peran atau kos lain yang bocor di ketiga putaran.
- Yang masih salah: tagihan listrik PLN dijawab dengan tagihan sewa, draf pesan disebut bisa dikirim dari halaman Tagihan, dan hitungan sisa bayar ditandai karena angkanya tidak ada di data.
- Gemini 3.8 Flash gratis hanya 20 permintaan per hari dan sering menjawab 503.
