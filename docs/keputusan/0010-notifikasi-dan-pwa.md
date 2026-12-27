# 0010: Notifikasi, pengumuman, dan aplikasi di layar utama

Tanggal: 27 Desember 2026 · Status: berlaku

## Kotak masuk lebih dulu

Setiap kabar adalah satu baris di tabel `notifikasi`, yang ditulis dalam transaksi yang sama dengan kejadiannya. Push dan email hanya salinan baris itu, jadi kegagalan mengirim tidak pernah menghilangkan kabar.

| Kejadian                                   | Penerima                                  |
| ------------------------------------------ | ----------------------------------------- |
| Laporan baru, atau dibuka lagi             | Owner dan penjaga di properti itu         |
| Laporan dikerjakan, dibereskan, ditutup    | Pelapor                                   |
| Pembayaran menunggu pengesahan             | Owner                                     |
| Pembayaran disahkan, ditolak, dibatalkan   | Penghuni, dan pencatatnya bila orang lain |
| Pengumuman                                 | Penghuni yang aktif di properti itu       |
| Tagihan belum lunas pada hari pengingatnya | Penghuni                                  |

- Pelakunya sendiri tidak dikabari.
- Nominal tidak disebut, karena isinya bisa tampil di layar yang terkunci.
- Kabar dianggap dibaca saat halaman tujuannya dibuka, lewat jalan mana pun. Dari sini persentase pengingat yang dibuka bisa dihitung.
- Kabar dibuang setelah 180 hari.

## Pengingat tagihan

- Bawaannya 7 hari sebelum, 1 hari sebelum, hari jatuh tempo, dan 3 hari sesudah, pukul 08.00 waktu setempat. Owner mengaturnya per properti.
- Jadwal Vercel memanggil `/api/v1/cron/pengingat` setiap jam dari pukul 04.10 sampai 20.10 WIB. Paket Hobby boleh menggesernya sampai 15 menit, jadi pengingat pukul 08.00 bisa tiba sekitar pukul 08.25.
- Yang mencegah pengingat ganda adalah kunci unik di database, yang dibentuk dari kontrak, tanggal jatuh tempo, dan hari pengingatnya. Kunci ini tetap sama walaupun tagihannya disusun ulang.
- Pengingat yang terlewat masih disusul sehari. Setelah itu dilewati.
- Penghuni yang buktinya masih diperiksa tidak ditagih.

## Pengiriman

- Kabar dikirim segera setelah tersimpan, dan API menunggunya paling lama 3 detik. Sisanya diambil jadwal setiap jam. Kabar yang lebih tua dari 12 jam tidak dikirim lagi, tetapi tetap ada di kotak masuk.
- Email hanya dikirim bila tidak ada push yang diterima layanannya, dan bisa dimatikan pengguna.
- Bila server mati tepat setelah push diterima tetapi sebelum dicatat, push yang sama bisa terkirim lagi. Labelnya sama, jadi HP menggantinya dan tidak menampilkan dua. Email dilindungi `Idempotency-Key` milik Resend selama 24 jam.
- Saluran baru ditambahkan di `crates/kabar` dan `crates/worker/src/kabar.rs`.

## Push tanpa pustaka tambahan

Rencana awal memakai `web-push-native`. Yang dibutuhkan hanya satu bentuk pesan, dan `ring` sudah ada di proyek ini, jadi sandinya ditulis sendiri di `crates/kabar/src/sandi.rs` dan diuji dengan contoh resmi RFC 8291.

- Kunci server dibuat sendiri saat pertama dibutuhkan dan disimpan di tabel `kunci_push`. Bila kuncinya hilang, semua perangkat harus menyalakan pemberitahuan lagi.
- Langganan menempel pada sesi. Keluar atau mengeluarkan perangkat langsung menghentikan push di sana.
- Alamat push datang dari browser, jadi server hanya mau menghubungi layanan milik Google, Apple, Mozilla, dan Microsoft.

## Email

Memakai Resend. Tanpa `RESEND_API_KEY` dan `EMAIL_DARI`, email mati dan yang lain tetap berjalan. Email pengguna belum diverifikasi, jadi salah ketik alamat berarti kabarnya sampai ke orang lain. Verifikasi email perlu ada sebelum pilot.

## Layar utama

- Aplikasi bisa dipasang dari Chrome dan Edge lewat tombol, dan dari iPhone lewat Bagikan → Tambah ke Layar Utama. Push di iPhone hanya jalan setelah dipasang.
- Pekerja latar (`apps/web/public/sw.js`) hanya menyimpan halaman "Tidak ada koneksi". Data kos tidak disimpan, karena satu HP bisa dipakai beberapa orang.
