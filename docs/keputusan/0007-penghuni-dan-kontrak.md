# 0007: Penghuni dan kontrak

Tanggal: 26 Desember 2026 · Status: berlaku

## Satu kamar, satu kontrak aktif

Dijaga dua kali. API mengunci properti sebelum mengubah kontrak, dan database punya indeks unik `kontrak_aktif_unik` yang tetap menolak walaupun kuncinya terlewat.

Kontrak yang baru mulai minggu depan juga sudah menempati kamarnya, dan tampil sebagai "Dipesan". Akibatnya, penghuni berikutnya untuk kamar yang masih terisi belum bisa dibuatkan kontrak. Penjaga bisa mengusulkannya lebih dulu, lalu owner menyetujui setelah kamarnya kosong. Beberapa usulan untuk satu kamar boleh.

## Status disimpan, tahap dihitung

Yang disimpan hanya usulan, aktif, selesai, dan batal. Tahap "akan masuk" dan "akan keluar" dihitung dari tanggal di zona waktu propertinya, jadi tidak perlu pekerjaan terjadwal.

Kontrak yang melewati tanggal akhirnya **tidak** selesai sendiri. Penghuninya masih di sana sampai proses keluar dilakukan, jadi halaman menampilkan "Masa sewa lewat ... hari".

## Harga disalin ke kontrak

Harga, kamar, dan periode bayar disalin ke `ketentuan_kontrak` dengan tanggal mulai berlakunya. Mengubah harga tipe atau harga kamar tidak menyentuh kontrak mana pun. Perpanjangan dan pindah kamar menambah baris baru, sehingga riwayatnya utuh dan tagihan di Sprint 5 bisa dihitung untuk tanggal kapan pun.

Pindah kamar hanya di properti yang sama, dan tidak bisa dijadwalkan ke depan. Pindah ke properti lain berarti kontrak selesai lalu dibuat baru.

## Proses keluar

Setiap barang yang terpasang harus diperiksa. Bila daftar barangnya berubah selagi formulir terbuka, API menolak dan meminta halaman dimuat ulang. Hasilnya: potongan, jaminan yang dikembalikan, atau kekurangan yang masih harus dibayar penghuni. Tidak satu pun bisa dihapus lewat aplikasi, karena hak hapusnya tidak diberikan di database.

Pelunasan kekurangan dicatat mulai Sprint 5, bersama tagihan.

## Peran

| Tindakan                                     | Owner | Penjaga              | Penghuni      |
| -------------------------------------------- | ----- | -------------------- | ------------- |
| Melihat kontrak dan kontak                   | Semua | Properti tugasnya    | Milik sendiri |
| Memasukkan penghuni                          | Ya    | Sebagai usulan       | Tidak         |
| Menarik usulan                               | Ya    | Usulannya sendiri    | Tidak         |
| Menyetujui, perpanjang, pindah, akhiri, ubah | Ya    | Tidak                | Tidak         |
| Mengundang penghuni ke aplikasi              | Ya    | Di properti tugasnya | Tidak         |

Penjaga yang tidak boleh melihat nominal tidak mengisi harga. Usulannya memakai harga kamar dan jaminan nol, lalu owner menentukan angka akhirnya.

Undangan penghuni sekarang selalu dibuat dari halaman kontraknya, supaya akun langsung tersambung ke data yang benar. Undangan penghuni dari halaman Undangan ditiadakan. Undangan lama yang tercecer tidak bisa merebut data yang sudah tersambung ke akun lain.

## Bangunan untuk penghuni

Penghuni menerima kamarnya sendiri secara lengkap. Untuk kamar lain, server hanya mengirim letak dan ukurannya supaya bangunannya bisa digambar. Nomor, tipe, barang, status, dan ID aslinya tidak dikirim. Setelah kontraknya selesai, penghuni masih bisa membuka riwayat kontraknya, tetapi tidak lagi bangunannya.

## Data pribadi

- Yang disimpan hanya nama dan nomor HP. Nomor KTP dan tanggal lahir tidak diminta. Untuk penghuni di bawah 18 tahun cukup satu tanda centang, lalu nama dan nomor HP walinya wajib diisi.
- Data tidak bisa disimpan tanpa persetujuan. Waktu dan versi pemberitahuannya dicatat. Teksnya ada di `apps/web/komponen/pemberitahuan-data.tsx`, dan versinya di `VERSI_PERSETUJUAN`.
- Riwayat perubahan menyebut nomor kamar, bukan nama penghuni, karena riwayat tidak bisa dihapus.

**Belum selesai:** penghuni berhak meminta datanya dihapus, dan aplikasi belum punya tombol untuk itu. Sampai Sprint 11, permintaan seperti ini dikerjakan langsung di database. Teks pemberitahuannya juga belum diperiksa konsultan hukum, dan itu harus terjadi sebelum rilis berbayar.

## Warna di 3D

Abu-abu kosong, hijau toska dipesan, biru terisi, biru muda akan kosong. Hijau, kuning, dan merah disimpan untuk status pembayaran di Sprint 5. Warnanya ada di garis depan dan lantai kamar, bagian dari geometri yang sudah ada, jadi jumlah perintah gambarnya tidak bertambah. Keterangan warna di atas gambar dan daftar di sampingnya selalu memakai ikon dan teks.

Simulasi susunan dan harga hanya muncul untuk kamar kosong.
