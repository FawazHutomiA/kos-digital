//! Setiap rute dicoba tanpa masuk, dengan akun organisasi lain, dan dengan
//! peran yang salah. Daftar rutenya dibaca dari spesifikasi API, jadi rute baru
//! yang belum tercantum di sini menggagalkan uji.

// Satu isian untuk semua rute membuat `json!` sangat dalam.
#![recursion_limit = "256"]

mod bantu;

use bantu::{GeminiTiruan, PNG, SANDI, Uji, jawaban_ai, midtrans::MidtransTiruan};
use kos_db::{MIGRASI, berkas::letak_berkas};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Tidak menyebut organisasi. Perilakunya diuji di `akun.rs` dan `status.rs`.
const TERBUKA: &[&str] = &[
    "GET /hidup",
    "GET /status",
    "POST /auth/daftar",
    "POST /auth/masuk",
    "POST /auth/sandi-baru",
    "POST /undangan/periksa",
    "POST /undangan/terima",
];

/// Butuh masuk, tetapi tidak menyebut organisasi.
const PRIBADI: &[&str] = &[
    "POST /auth/keluar",
    "GET /auth/saya",
    "GET /auth/sesi",
    "DELETE /auth/sesi/{sesi}",
    "POST /organisasi",
    "POST /undangan/gabung",
    "PUT /akun",
    "PUT /akun/kata-sandi",
    "GET /akun/salinan",
    "POST /akun/hapus",
    "GET /akun/dua-langkah",
    "POST /akun/dua-langkah",
    "POST /akun/dua-langkah/aktifkan",
    "POST /akun/dua-langkah/matikan",
    "GET /akun/notifikasi",
    "PUT /akun/notifikasi",
    "PUT /akun/push",
    "DELETE /akun/push",
    "POST /akun/push/coba",
];

/// Hanya untuk admin platform. Bagi pengguna lain alamatnya seperti tidak ada.
/// Perilakunya diuji di `langganan.rs`.
const ADMIN: &[&str] = &[
    "GET /admin",
    "POST /admin/tagihan/{faktur}/sahkan",
    "POST /admin/tagihan/{faktur}/tolak",
    "POST /admin/pelanggan/{pelanggan}/perpanjang",
    "PUT /admin/pengaturan",
];

const O: &[&str] = &["owner"];
const OP: &[&str] = &["owner", "penjaga"];
const SEMUA: &[&str] = &["owner", "penjaga", "penghuni"];

const ORGANISASI: &[(&str, &[&str])] = &[
    ("GET /organisasi/{organisasi}/properti", SEMUA),
    ("DELETE /organisasi/{organisasi}/penghuni/{penghuni}", O),
    ("POST /organisasi/{organisasi}/penutupan", O),
    ("DELETE /organisasi/{organisasi}/penutupan", O),
    ("POST /organisasi/{organisasi}/properti", O),
    ("GET /organisasi/{organisasi}/properti/{properti}", SEMUA),
    ("PUT /organisasi/{organisasi}/properti/{properti}", O),
    ("POST /organisasi/{organisasi}/properti/{properti}/tipe", O),
    ("POST /organisasi/{organisasi}/properti/{properti}/kamar", O),
    ("PUT /organisasi/{organisasi}/tipe/{tipe}", O),
    ("DELETE /organisasi/{organisasi}/tipe/{tipe}", O),
    ("GET /organisasi/{organisasi}/kamar/{kamar}", SEMUA),
    ("PUT /organisasi/{organisasi}/kamar/{kamar}", O),
    ("PUT /organisasi/{organisasi}/kamar/{kamar}/arsip", O),
    ("PUT /organisasi/{organisasi}/barang/{barang}", O),
    ("POST /organisasi/{organisasi}/barang/{barang}/ganti", O),
    ("GET /organisasi/{organisasi}/kontrak", SEMUA),
    ("POST /organisasi/{organisasi}/kontrak", OP),
    ("GET /organisasi/{organisasi}/kontrak/{kontrak}", SEMUA),
    ("POST /organisasi/{organisasi}/kontrak/{kontrak}/setujui", O),
    (
        "POST /organisasi/{organisasi}/kontrak/{kontrak}/batalkan",
        OP,
    ),
    (
        "POST /organisasi/{organisasi}/kontrak/{kontrak}/perpanjang",
        O,
    ),
    ("POST /organisasi/{organisasi}/kontrak/{kontrak}/pindah", O),
    ("PUT /organisasi/{organisasi}/kontrak/{kontrak}/jaminan", O),
    (
        "PUT /organisasi/{organisasi}/kontrak/{kontrak}/rencana-keluar",
        O,
    ),
    ("POST /organisasi/{organisasi}/kontrak/{kontrak}/akhiri", O),
    ("PUT /organisasi/{organisasi}/penghuni/{penghuni}", O),
    (
        "POST /organisasi/{organisasi}/penghuni/{penghuni}/undangan",
        OP,
    ),
    ("GET /organisasi/{organisasi}/tagihan", SEMUA),
    (
        "GET /organisasi/{organisasi}/kontrak/{kontrak}/tagihan",
        SEMUA,
    ),
    ("GET /organisasi/{organisasi}/pembayaran", OP),
    (
        "POST /organisasi/{organisasi}/kontrak/{kontrak}/pembayaran",
        SEMUA,
    ),
    (
        "POST /organisasi/{organisasi}/kontrak/{kontrak}/berkas",
        &["owner", "penghuni"],
    ),
    (
        "POST /organisasi/{organisasi}/pembayaran/{pembayaran}/sahkan",
        O,
    ),
    // Tiga berikut ini boleh bagi penjaga karena ia sendiri yang mencatatnya.
    // Yang dicatat orang lain diuji di `tagihan.rs`.
    (
        "POST /organisasi/{organisasi}/pembayaran/{pembayaran}/batalkan",
        SEMUA,
    ),
    (
        "GET /organisasi/{organisasi}/pembayaran/{pembayaran}/kuitansi",
        SEMUA,
    ),
    (
        "GET /organisasi/{organisasi}/pembayaran/{pembayaran}/bukti",
        SEMUA,
    ),
    (
        "POST /organisasi/{organisasi}/tagihan/{tagihan}/batalkan",
        O,
    ),
    (
        "POST /organisasi/{organisasi}/tagihan/{tagihan}/hapus-denda",
        O,
    ),
    (
        "PUT /organisasi/{organisasi}/properti/{properti}/aturan-tagihan",
        O,
    ),
    (
        "POST /organisasi/{organisasi}/pembayaran/{pembayaran}/kembalikan",
        O,
    ),
    ("GET /organisasi/{organisasi}/pembayaran-online", O),
    ("PUT /organisasi/{organisasi}/pembayaran-online", O),
    ("DELETE /organisasi/{organisasi}/pembayaran-online", O),
    ("POST /organisasi/{organisasi}/pembayaran-online/coba", O),
    (
        "POST /organisasi/{organisasi}/kontrak/{kontrak}/bayar-online",
        &["penghuni"],
    ),
    (
        "POST /organisasi/{organisasi}/transaksi-online/{transaksi}/periksa",
        &["owner", "penghuni"],
    ),
    (
        "POST /organisasi/{organisasi}/transaksi-online/{transaksi}/beres",
        O,
    ),
    // Penghuni memakai laporannya sendiri. Laporan orang lain diuji di `perawatan.rs`.
    ("GET /organisasi/{organisasi}/keluhan", SEMUA),
    ("POST /organisasi/{organisasi}/keluhan", SEMUA),
    ("GET /organisasi/{organisasi}/keluhan/{keluhan}", SEMUA),
    (
        "POST /organisasi/{organisasi}/keluhan/{keluhan}/langkah",
        SEMUA,
    ),
    (
        "GET /organisasi/{organisasi}/keluhan/{keluhan}/foto/{foto}",
        SEMUA,
    ),
    (
        "POST /organisasi/{organisasi}/properti/{properti}/berkas",
        SEMUA,
    ),
    ("GET /organisasi/{organisasi}/pengeluaran", O),
    ("POST /organisasi/{organisasi}/pengeluaran", O),
    (
        "POST /organisasi/{organisasi}/pengeluaran/{pengeluaran}/batalkan",
        O,
    ),
    (
        "GET /organisasi/{organisasi}/pengeluaran/{pengeluaran}/nota",
        OP,
    ),
    ("POST /organisasi/{organisasi}/barang/{barang}/servis", OP),
    ("GET /organisasi/{organisasi}/saran-ganti", OP),
    (
        "PUT /organisasi/{organisasi}/properti/{properti}/harga-barang",
        O,
    ),
    // Kotak masuk hanya berisi kabar milik akun yang masuk.
    ("GET /organisasi/{organisasi}/notifikasi", SEMUA),
    ("POST /organisasi/{organisasi}/notifikasi/dibaca", SEMUA),
    ("GET /organisasi/{organisasi}/pengumuman", SEMUA),
    ("POST /organisasi/{organisasi}/pengumuman", OP),
    // Penjaga hanya menarik buatannya sendiri, diuji di `notifikasi.rs`.
    (
        "POST /organisasi/{organisasi}/pengumuman/{pengumuman}/tarik",
        OP,
    ),
    (
        "PUT /organisasi/{organisasi}/properti/{properti}/pengingat",
        O,
    ),
    ("GET /organisasi/{organisasi}/anggota", O),
    ("PUT /organisasi/{organisasi}/anggota/{anggota}", O),
    ("DELETE /organisasi/{organisasi}/anggota/{anggota}", O),
    (
        "POST /organisasi/{organisasi}/anggota/{anggota}/tautan-sandi",
        O,
    ),
    ("GET /organisasi/{organisasi}/undangan", OP),
    ("POST /organisasi/{organisasi}/undangan", O),
    ("DELETE /organisasi/{organisasi}/undangan/{undangan}", OP),
    ("GET /organisasi/{organisasi}/riwayat", O),
    ("GET /organisasi/{organisasi}/laporan", O),
    ("GET /organisasi/{organisasi}/laporan/{jenis}", O),
    ("POST /organisasi/{organisasi}/properti/{properti}/impor", O),
    ("POST /organisasi/{organisasi}/pemakaian", SEMUA),
    ("GET /organisasi/{organisasi}/ai", SEMUA),
    ("PUT /organisasi/{organisasi}/ai", O),
    // Pertanyaan khusus owner. Isi jawabannya per peran diuji di `asisten.rs`.
    ("GET /organisasi/{organisasi}/ai/cepat/{kode}", O),
    ("POST /organisasi/{organisasi}/ai/tanya", SEMUA),
    ("GET /organisasi/{organisasi}/langganan", O),
    ("POST /organisasi/{organisasi}/langganan", O),
    ("DELETE /organisasi/{organisasi}/langganan/{faktur}", O),
    ("POST /organisasi/{organisasi}/langganan/{faktur}/bayar", O),
    ("GET /organisasi/{organisasi}/bantuan", O),
    ("POST /organisasi/{organisasi}/bantuan", O),
    ("DELETE /organisasi/{organisasi}/bantuan", O),
    ("GET /organisasi/{organisasi}/ekspor", O),
];

fn semua_rute() -> Vec<String> {
    let spek = serde_json::to_value(kos_api::openapi()).expect("spesifikasi");
    let rute = spek["paths"].as_object().expect("daftar rute");
    rute.iter()
        .flat_map(|(path, metode)| {
            let path = path.strip_prefix("/api/v1").expect("awalan tetap");
            let metode = metode.as_object().expect("metode").keys();
            metode.map(move |m| format!("{} {path}", m.to_uppercase()))
        })
        .collect()
}

#[test]
fn setiap_rute_punya_aturan_hak_akses() {
    let mut ada = semua_rute();
    let mut tercantum: Vec<String> = TERBUKA
        .iter()
        .chain(PRIBADI)
        .chain(ADMIN)
        .copied()
        .chain(ORGANISASI.iter().map(|(r, _)| *r))
        .map(str::to_owned)
        .collect();
    ada.sort();
    tercantum.sort();
    assert_eq!(ada, tercantum);
}

struct Sasaran {
    organisasi: Uuid,
    properti: Uuid,
    pembuat: Uuid,
    /// Keanggotaan penghuni yang ikut diuji. Kontraknya tersambung ke sana.
    penghuni: Uuid,
    /// Dari percobaan terakhir, dipakai di isian.
    tipe: Uuid,
    kosong: Uuid,
    barang: Uuid,
    berkas: Uuid,
    nota: Uuid,
    tanggal: Value,
}

impl Sasaran {
    /// Sasaran baru untuk setiap percobaan, karena sebagian rute menghapusnya.
    async fn siapkan(&mut self, u: &Uji, rute: &str) -> (String, String, Vec<Uuid>) {
        let pool = &u.pool;
        let (anggota, undangan): (Uuid, Uuid) = sqlx::query_as(
            "WITH p AS (
                 INSERT INTO pengguna (nama, email, kata_sandi)
                 VALUES ('Sasaran', gen_random_uuid() || '@uji.test', 'x') RETURNING id
             ), k AS (
                 INSERT INTO keanggotaan (organisasi_id, pengguna_id, peran)
                 SELECT $1, id, 'penjaga' FROM p RETURNING id
             ), u AS (
                 INSERT INTO undangan (organisasi_id, token_hash, peran, dibuat_oleh, kedaluwarsa)
                 VALUES ($1, sha256(gen_random_uuid()::text::bytea), 'penghuni', $2, now() + interval '1 day')
                 RETURNING id
             )
             SELECT k.id, u.id FROM k, u",
        )
        .bind(self.organisasi)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran");
        // Kamar dari percobaan sebelumnya disingkirkan supaya batas 100 kamar tidak tercapai.
        sqlx::query("UPDATE kamar SET diarsipkan_pada = now() WHERE properti_id = $1")
            .bind(self.properti)
            .execute(pool)
            .await
            .expect("arsipkan");
        // Tipe yang akan dihapus tidak boleh sedang dipakai kamar.
        let (tipe, kamar, kosong, barang): (Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(
            "WITH t AS (
                 INSERT INTO tipe_kamar (organisasi_id, properti_id, nama, lebar_cm, panjang_cm, harga, barang)
                 SELECT $1, $2, gen_random_uuid()::text, 300, 400, 0, '{ac}' FROM generate_series(1, 2)
                 RETURNING id
             ), k AS (
                 INSERT INTO kamar (organisasi_id, properti_id, tipe_id, nomor, lantai)
                 SELECT $1, $2, (SELECT max(id::text)::uuid FROM t), left(gen_random_uuid()::text, 8), 1
                 FROM generate_series(1, 2) RETURNING id
             ), isi AS (SELECT min(id::text)::uuid AS id, max(id::text)::uuid AS kosong FROM k
             ), b AS (
                 INSERT INTO barang (organisasi_id, kamar_id, jenis) SELECT $1, id, 'ac' FROM isi RETURNING id
             )
             SELECT (SELECT min(id::text)::uuid FROM t), isi.id, isi.kosong, b.id FROM isi, b",
        )
        .bind(self.organisasi)
        .bind(self.properti)
        .fetch_one(pool)
        .await
        .expect("sasaran bangunan");
        // Undangan hanya untuk penghuni yang belum punya akun.
        let akun = (!rute.ends_with("{penghuni}/undangan")).then_some(self.penghuni);
        let status = if rute.ends_with("/setujui") || rute.ends_with("{kontrak}/batalkan") {
            "usulan"
        } else {
            "aktif"
        };
        // Data pribadi hanya bisa dihapus setelah orangnya tidak tinggal lagi.
        let (akun, status) = if rute == "DELETE /organisasi/{organisasi}/penghuni/{penghuni}" {
            (None, "batal")
        } else {
            (akun, status)
        };
        let (kontrak, penghuni): (Uuid, Uuid) = sqlx::query_as(
            "WITH p AS (
                 INSERT INTO penghuni (organisasi_id, nama, nomor_hp, persetujuan_versi, keanggotaan_id)
                 VALUES ($1, 'Penghuni', '+6281234567890', 1, $2) RETURNING id
             ), k AS (
                 INSERT INTO kontrak (organisasi_id, penghuni_id, kamar_id, status, mulai, tanggal_tagih, jaminan, dibuat_oleh)
                 SELECT $1, id, $3, $4::text::status_kontrak, '2025-01-01', 1, 0, $5 FROM p RETURNING id
             ), t AS (
                 INSERT INTO ketentuan_kontrak (organisasi_id, kontrak_id, berlaku, kamar_id, harga, periode_bulan)
                 SELECT $1, id, '2025-01-01', $3, 1000000, 1 FROM k
             )
             SELECT k.id, p.id FROM k, p",
        )
        .bind(self.organisasi)
        .bind(akun)
        .bind(kamar)
        .bind(status)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran kontrak");
        // Satu ajuan dengan bukti, dan satu berkas yang belum dipakai.
        let sah = rute.ends_with("/kuitansi") || rute.ends_with("/kembalikan");
        let (tagihan, pembayaran, bukti, bebas): (Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(
            "WITH t AS (
                 INSERT INTO tagihan (organisasi_id, kontrak_id, jenis, dari, sampai, jumlah,
                                      tenggang_hari, denda_per_hari, denda_maks)
                 VALUES ($1, $2, 'sewa', '2025-01-01', '2025-02-01', 1000000, 3, 10000, 150000)
                 RETURNING id
             ), b AS (
                 INSERT INTO berkas (organisasi_id, kontrak_id, jenis, ukuran, pengunggah_id)
                 SELECT $1, $2, 'image/png', 1, $3 FROM generate_series(1, 2) RETURNING id
             ), pakai AS (SELECT min(id::text)::uuid AS id, max(id::text)::uuid AS bebas FROM b
             ), p AS (
                 INSERT INTO pembayaran (organisasi_id, kontrak_id, kunci, jumlah, tanggal, metode,
                                         status, berkas_id, dicatat_oleh, diputus_oleh, diputus_pada, nomor_kuitansi)
                 SELECT $1, $2, gen_random_uuid(), 1000, '2025-01-01', 'transfer',
                        CASE WHEN $4 THEN 'sah' ELSE 'menunggu' END::status_pembayaran, id, $3,
                        CASE WHEN $4 THEN $3 END, CASE WHEN $4 THEN now() END,
                        CASE WHEN $4 THEN (random() * 1e9)::bigint END
                 FROM pakai RETURNING id
             )
             SELECT t.id, p.id, pakai.id, pakai.bebas FROM t, p, pakai",
        )
        .bind(self.organisasi)
        .bind(kontrak)
        .bind(self.pembuat)
        .bind(sah)
        .fetch_one(pool)
        .await
        .expect("sasaran pembayaran");
        let letak = letak_berkas(self.organisasi, bukti);
        let simpan = u.gudang.simpan(&letak, "image/png", PNG.to_vec());
        simpan.await.expect("bukti tersimpan");
        // Yang lama ditutup supaya batas laporan per penghuni tidak tercapai.
        sqlx::query("UPDATE keluhan SET status = 'selesai'")
            .execute(pool)
            .await
            .expect("tutup keluhan");
        // Keluhan berfoto dari pelaku, dan servis bernota untuk keluhan itu.
        let (keluhan, pengeluaran, foto, nota): (Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(
            "WITH b AS (
                 INSERT INTO berkas (organisasi_id, properti_id, jenis, ukuran, pengunggah_id)
                 SELECT $1, $2, 'image/png', 1, $5 FROM generate_series(1, 2) RETURNING id
             ), pakai AS (SELECT min(id::text)::uuid AS foto, max(id::text)::uuid AS nota FROM b
             ), q AS (
                 INSERT INTO keluhan (organisasi_id, properti_id, kamar_id, barang_id, pelapor_id, kunci, isi)
                 VALUES ($1, $2, $3, $4, $5, gen_random_uuid(), 'Bocor') RETURNING id
             ), f AS (
                 INSERT INTO keluhan_foto (organisasi_id, keluhan_id, berkas_id)
                 SELECT $1, q.id, foto FROM q, pakai
             ), x AS (
                 INSERT INTO pengeluaran (organisasi_id, properti_id, kategori, kamar_id, barang_id, keluhan_id,
                                          kunci, tanggal, jumlah, catatan, berkas_id, dicatat_oleh)
                 SELECT $1, $2, 'servis', $3, $4, q.id, gen_random_uuid(), '2026-01-01', 1, 'Cuci', nota, $5
                 FROM q, pakai RETURNING id
             )
             SELECT q.id, x.id, foto, nota FROM q, x, pakai",
        )
        .bind(self.organisasi)
        .bind(self.properti)
        .bind(kamar)
        .bind(barang)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran keluhan");
        for berkas in [foto, nota] {
            let letak = letak_berkas(self.organisasi, berkas);
            let simpan = u.gudang.simpan(&letak, "image/png", PNG.to_vec());
            simpan.await.expect("berkas tersimpan");
        }
        self.nota = if rute.ends_with("/servis") {
            sqlx::query_scalar(
                "INSERT INTO berkas (organisasi_id, properti_id, jenis, ukuran, pengunggah_id)
                 VALUES ($1, $2, 'image/png', 1, $3) RETURNING id",
            )
            .bind(self.organisasi)
            .bind(self.properti)
            .bind(self.pembuat)
            .fetch_one(pool)
            .await
            .expect("nota")
        } else {
            Uuid::nil()
        };
        let (pengumuman, notifikasi): (Uuid, Uuid) = sqlx::query_as(
            "WITH u AS (
                 INSERT INTO pengumuman (organisasi_id, properti_id, kunci, judul, isi, dibuat_oleh)
                 VALUES ($1, $2, gen_random_uuid(), 'Air mati', 'Sampai sore', $3) RETURNING id
             ), n AS (
                 INSERT INTO notifikasi (organisasi_id, pengguna_id, jenis, kunci, judul, isi, tujuan, pengumuman_id)
                 SELECT $1, $3, 'pengumuman', id, 'Air mati', 'Sampai sore', '/pengumuman', id FROM u RETURNING id
             )
             SELECT u.id, n.id FROM u, n",
        )
        .bind(self.organisasi)
        .bind(self.properti)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran pengumuman");
        let akun = u
            .pasang_midtrans(self.organisasi, self.pembuat, rute.ends_with("/coba"))
            .await;
        let transaksi: Uuid = sqlx::query_scalar(
            "INSERT INTO transaksi_online (id, organisasi_id, akun_id, kontrak_id, jumlah, kedaluwarsa, dibuat_oleh)
             VALUES (gen_random_uuid(), $1, $2, $3, 1000, now() + interval '1 day', $4) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(akun)
        .bind(kontrak)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran transaksi");
        // Satu kos hanya punya satu tagihan langganan yang terbuka.
        sqlx::query("UPDATE faktur SET status = 'batal' WHERE organisasi_id = $1")
            .bind(self.organisasi)
            .execute(pool)
            .await
            .expect("tutup faktur");
        let faktur: Uuid = sqlx::query_scalar(
            "INSERT INTO faktur (organisasi_id, paket, bulan, kamar, harga, dibuat_oleh)
             VALUES ($1, 'pro', 1, 1, 150000, $2) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(self.pembuat)
        .fetch_one(pool)
        .await
        .expect("sasaran faktur");
        self.berkas = bebas;
        self.tipe = tipe;
        self.kosong = kosong;
        self.barang = barang;
        // Rencana keluar tidak boleh tanggal yang sudah lewat, jadi yang diuji penghapusannya.
        self.tanggal = if rute.ends_with("/rencana-keluar") {
            Value::Null
        } else {
            json!("2026-01-01")
        };
        // Kamar yang masih berpenghuni tidak bisa diarsipkan.
        let kamar_dituju = if rute.ends_with("/arsip") {
            kosong
        } else {
            kamar
        };
        let (metode, path) = rute.split_once(' ').expect("metode dan path");
        let path = path
            .replace("{anggota}", &anggota.to_string())
            .replace("{undangan}", &undangan.to_string())
            .replace("{properti}", &self.properti.to_string())
            .replace("{tipe}", &tipe.to_string())
            .replace("{kamar}", &kamar_dituju.to_string())
            .replace("{kontrak}", &kontrak.to_string())
            .replace("{penghuni}", &penghuni.to_string())
            .replace("{tagihan}", &tagihan.to_string())
            .replace("{pembayaran}", &pembayaran.to_string())
            .replace("{keluhan}", &keluhan.to_string())
            .replace("{foto}", &foto.to_string())
            .replace("{pengumuman}", &pengumuman.to_string())
            .replace("{pengeluaran}", &pengeluaran.to_string())
            .replace("{barang}", &barang.to_string())
            .replace("{faktur}", &faktur.to_string())
            .replace("{transaksi}", &transaksi.to_string())
            .replace("{jenis}", "transaksi")
            .replace("{kode}", "uang")
            .replace("/impor", "/impor?simpan=true&setuju_data=true");
        (
            metode.to_owned(),
            path,
            vec![
                self.properti,
                anggota,
                undangan,
                tipe,
                kamar,
                kosong,
                barang,
                kontrak,
                penghuni,
                tagihan,
                pembayaran,
                keluhan,
                pengeluaran,
                foto,
                pengumuman,
                notifikasi,
                faktur,
                transaksi,
            ],
        )
    }

    fn isian(&self, rute: &str, peran: &str) -> Value {
        let mut isi = self.isian_umum(peran);
        // Nama kolomnya sama dengan rute lain, tetapi isinya berbeda.
        if rute.ends_with("/harga-barang") {
            return json!([{"jenis": "ac", "harga": 4_000_000}]);
        }
        if rute.ends_with("/keluhan") {
            isi["kamar"] = Value::Null;
            isi["barang"] = Value::Null;
        }
        if rute.ends_with("/pengeluaran") {
            isi["berkas"] = Value::Null;
        }
        if ["/keluhan", "/pengeluaran", "/pengumuman"]
            .iter()
            .any(|r| rute.ends_with(r))
        {
            isi["properti"] = json!(self.properti);
        }
        if rute.ends_with("/pembayaran-online") {
            isi["kunci"] = json!(bantu::midtrans::KUNCI);
        }
        if rute.ends_with("/bayar-online") {
            isi["jumlah"] = json!(10_000);
        }
        if rute.ends_with("/bantuan") {
            isi["jam"] = json!(1);
        }
        if rute.ends_with("/servis") {
            isi["berkas"] = json!(self.nota);
        }
        isi
    }

    /// Memenuhi isian semua rute sekaligus. Kolom yang tidak dikenal diabaikan API.
    fn isian_umum(&self, peran: &str) -> Value {
        let acak = Uuid::new_v4().to_string();
        json!({
            "nama": acak,
            "properti": [self.properti],
            "lihat_nominal": false,
            "peran": "penjaga",
            "zona_waktu": "wib",
            "jumlah_lantai": 1,
            "kamar_per_lantai": 1,
            "lebar_cm": 300,
            "panjang_cm": 400,
            "harga": 1_000_000,
            "harga_khusus": null,
            "barang": ["ac"],
            "lantai": 1,
            "tipe": self.tipe,
            "nomor": acak[..8],
            "daftar_nomor": [acak[24..34]],
            "diarsipkan": true,
            "dipasang": "2026-01-01",
            "tanggal": self.tanggal,
            "kamar": self.kosong,
            "penghuni": null,
            "data_penghuni": {"nama": "Sari", "nomor_hp": "081234567890", "wali": null},
            "setuju_data": true,
            "nomor_hp": "081234567890",
            "wali": null,
            "mulai": "2026-01-01",
            "berlaku": "2026-01-01",
            "sampai": null,
            "periode_bulan": 1,
            "tanggal_tagih": null,
            "jaminan": 0,
            "alasan": "Uji",
            "pemeriksaan": [{"barang": self.barang, "kondisi": "baik", "biaya": 0}],
            "potongan": [],
            "kunci": Uuid::new_v4(),
            "jumlah": 1000,
            "metode": if peran == "penghuni" { "transfer" } else { "tunai" },
            "berkas": (peran == "penghuni").then_some(self.berkas),
            "tenggang_hari": 3,
            "denda_per_hari": 10_000,
            "denda_maks": 150_000,
            "cara_bayar": "",
            "isi": "Keran bocor",
            "foto": [],
            "langkah": "tutup",
            "lewat": "manual",
            "catatan": "Uji",
            "kategori": "listrik",
            "keluhan": null,
            "judul": "Air mati",
            "tujuan": "/pengumuman",
            "hari": [-7, 0],
            "jam": 8,
            "fitur": "daftar_kamar",
            "detik": null,
            "aktif": true,
            "setuju": true,
            "pertanyaan": "Halo",
            "riwayat": [],
            "paket": "pro",
            "bulan": 1,
            "pengirim": "Budi",
            "kata_sandi": SANDI,
        })
    }
}

async fn buka_langganan(u: &Uji) {
    sqlx::query("UPDATE pengaturan_platform SET cara_bayar = 'Transfer uji'")
        .execute(&u.pool)
        .await
        .expect("pengaturan");
}

async fn pengguna(u: &Uji, sesi: &str) -> Uuid {
    bantu::id(&u.get(sesi, "/auth/saya").await.harus(200).isi["id"])
}

#[sqlx::test(migrator = "MIGRASI")]
async fn rute_menolak_yang_tidak_berhak(pool: PgPool) {
    let ai = GeminiTiruan::baru(|_| vec![jawaban_ai("Baik.")]);
    let mut u = Uji::baru(pool);
    let _midtrans = MidtransTiruan::pasang(&mut u);
    u.ganti_ai(Some(ai.klien()));
    let (owner, a) = u.owner("a@kos.id", "Kos A").await;
    u.dua_langkah(&owner).await;
    let (owner_b, b) = u.owner("b@kos.id", "Kos B").await;
    for (sesi, organisasi) in [(&owner, a), (&owner_b, b)] {
        u.nyalakan_ai(sesi, organisasi).await;
    }
    let properti = u.properti(&owner, a, "Melati").await;
    let mut sesi = vec![("owner", owner.clone())];
    let token = u.undang(&owner, a, "penjaga", &[properti]).await;
    let masuk = u.terima(&token, "081200000001").await.harus(204);
    sesi.push(("penjaga", masuk.cookie.expect("masuk")));
    let masuk = u.penghuni(&owner, a, properti, "081200000002").await;
    sesi.push(("penghuni", masuk));
    let penghuni = u.anggota(&owner, a, "081200000002").await;
    buka_langganan(&u).await;

    for rute in PRIBADI.iter().chain(ADMIN) {
        let (metode, path) = rute.split_once(' ').expect("metode dan path");
        let path = path.replace("{sesi}", &Uuid::now_v7().to_string());
        let jawaban = u.kirim("", metode, &path, json!({"token": "x", "nama": "x"}));
        assert_eq!(jawaban.await.kode, 401, "{rute} tanpa masuk");
    }
    for rute in ADMIN {
        let (metode, path) = rute.split_once(' ').expect("metode dan path");
        let path = path
            .replace("{faktur}", &Uuid::now_v7().to_string())
            .replace("{pelanggan}", &a.to_string());
        let isi = json!({"hari": 1, "alasan": "x", "cara_bayar": "x"});
        let jawaban = u.kirim(&owner, metode, &path, isi).await;
        assert_eq!(jawaban.kode, 404, "{rute} oleh owner");
    }

    for (rute, boleh) in ORGANISASI {
        let mut milik_a = Sasaran {
            organisasi: a,
            properti,
            pembuat: pengguna(&u, &owner).await,
            penghuni,
            tipe: Uuid::nil(),
            kosong: Uuid::nil(),
            barang: Uuid::nil(),
            berkas: Uuid::nil(),
            nota: Uuid::nil(),
            tanggal: Value::Null,
        };
        let ke =
            |path: &str, organisasi: Uuid| path.replace("{organisasi}", &organisasi.to_string());
        let (metode, path, id_a) = milik_a.siapkan(&u, rute).await;
        let isi = milik_a.isian(rute, "owner");

        let tanpa = u.kirim("", &metode, &ke(&path, a), isi.clone()).await;
        assert_eq!(tanpa.kode, 401, "{rute} tanpa masuk");

        // Owner organisasi lain membuka alamat organisasi A.
        let asing = u.kirim(&owner_b, &metode, &ke(&path, a), isi.clone()).await;
        assert_eq!(asing.kode, 404, "{rute} dari organisasi lain");
        assert_eq!(asing.isi["kode"], "tidak_ditemukan");

        // Owner B memakai alamatnya sendiri, tetapi dengan ID milik A.
        let campur = u.kirim(&owner_b, &metode, &ke(&path, b), isi).await;
        let menyebut_id_a = !path.ends_with("/anggota")
            && !path.ends_with("/riwayat")
            && !path.ends_with("/properti")
            && *rute != "GET /organisasi/{organisasi}/keluhan"
            && *rute != "GET /organisasi/{organisasi}/pengeluaran"
            && !path.ends_with("/saran-ganti")
            && !path.contains("/notifikasi")
            && !path.contains("/laporan")
            && !path.ends_with("/pemakaian")
            && !path.ends_with("/langganan")
            && !path.ends_with("/bantuan")
            && !path.ends_with("/penutupan")
            && !path.ends_with("/ekspor")
            && !path.contains("/pembayaran-online")
            // Owner sudah ditolak sebelum kontraknya dicari.
            && !path.ends_with("/bayar-online")
            && !path.contains("/ai")
            && *rute != "GET /organisasi/{organisasi}/pengumuman"
            && *rute != "GET /organisasi/{organisasi}/tagihan"
            && *rute != "GET /organisasi/{organisasi}/pembayaran"
            && *rute != "GET /organisasi/{organisasi}/kontrak"
            && *rute != "GET /organisasi/{organisasi}/undangan";
        if menyebut_id_a {
            assert_eq!(campur.kode, 404, "{rute} dengan ID organisasi lain");
        }
        let teks = campur.isi.to_string();
        for id in id_a {
            assert!(!teks.contains(&id.to_string()), "{rute} membocorkan {id}");
        }

        for (peran, sesi) in &sesi {
            // Penjaga hanya boleh membatalkan undangan buatannya sendiri.
            milik_a.pembuat = pengguna(&u, sesi).await;
            let (metode, path, _) = milik_a.siapkan(&u, rute).await;
            let jawaban = if rute.ends_with("/berkas") {
                u.unggah(sesi, &ke(&path, a), PNG).await
            } else if rute.ends_with("/impor") {
                let isi = format!("Nomor kamar;Lantai;Tipe kamar\nX{peran};1;{peran}");
                sqlx::query("UPDATE tipe_kamar SET nama = $2 WHERE id = $1")
                    .bind(milik_a.tipe)
                    .bind(*peran)
                    .execute(&u.pool)
                    .await
                    .expect("nama tipe");
                u.unggah(sesi, &ke(&path, a), isi.as_bytes()).await
            } else {
                u.kirim(sesi, &metode, &ke(&path, a), milik_a.isian(rute, peran))
                    .await
            };
            if boleh.contains(peran) {
                assert!(
                    jawaban.kode.is_success(),
                    "{rute} oleh {peran}: {jawaban:?}"
                );
            } else {
                assert_eq!(jawaban.kode, 403, "{rute} oleh {peran}");
            }
        }
    }
}

/// Yang tetap boleh diubah setelah langganan berakhir. Rute baru yang mengubah
/// data harus terkunci, kecuali sengaja ditambahkan di sini dan di `masuk.rs`.
const TETAP_BOLEH: &[&str] = &[
    "POST /organisasi/{organisasi}/langganan",
    "POST /organisasi/{organisasi}/langganan/{faktur}/bayar",
    "DELETE /organisasi/{organisasi}/langganan/{faktur}",
    "POST /organisasi/{organisasi}/bantuan",
    "DELETE /organisasi/{organisasi}/bantuan",
    "PUT /organisasi/{organisasi}/kamar/{kamar}/arsip",
    "DELETE /organisasi/{organisasi}/anggota/{anggota}",
    "POST /organisasi/{organisasi}/anggota/{anggota}/tautan-sandi",
    "DELETE /organisasi/{organisasi}/undangan/{undangan}",
    "DELETE /organisasi/{organisasi}/penghuni/{penghuni}",
    "POST /organisasi/{organisasi}/penutupan",
    "DELETE /organisasi/{organisasi}/penutupan",
    "POST /organisasi/{organisasi}/notifikasi/dibaca",
    "POST /organisasi/{organisasi}/pemakaian",
    "POST /organisasi/{organisasi}/transaksi-online/{transaksi}/periksa",
    "DELETE /organisasi/{organisasi}/pembayaran-online",
];

/// Semua rute dicoba di kos yang langganannya berakhir, lalu sebagai admin
/// platform sebelum, selama, dan setelah izin owner.
#[sqlx::test(migrator = "MIGRASI")]
async fn kos_terkunci_dan_akses_bantuan_hanya_melihat(pool: PgPool) {
    let ai = GeminiTiruan::baru(|_| vec![jawaban_ai("Baik.")]);
    let mut u = Uji::baru(pool);
    let _midtrans = MidtransTiruan::pasang(&mut u);
    u.ganti_ai(Some(ai.klien()));
    let (owner, a) = u.owner("a@kos.id", "Kos A").await;
    u.dua_langkah(&owner).await;
    u.nyalakan_ai(&owner, a).await;
    let properti = u.properti(&owner, a, "Melati").await;
    u.penghuni(&owner, a, properti, "081200000002").await;
    let penghuni = u.anggota(&owner, a, "081200000002").await;
    let (admin, _) = u.owner("admin@kos.id", "Kos Admin").await;
    sqlx::query("INSERT INTO admin_platform (pengguna_id) VALUES ($1)")
        .bind(pengguna(&u, &admin).await)
        .execute(&u.pool)
        .await
        .expect("admin");
    u.dua_langkah(&admin).await;
    buka_langganan(&u).await;
    let sampai = |hari: i32| {
        sqlx::query("UPDATE langganan SET sampai = (now() AT TIME ZONE 'Asia/Jakarta')::date + $2 WHERE organisasi_id = $1")
            .bind(a)
            .bind(hari)
            .execute(&u.pool)
    };
    let izin = format!("/organisasi/{a}/bantuan");
    let mut s = Sasaran {
        organisasi: a,
        properti,
        pembuat: pengguna(&u, &owner).await,
        penghuni,
        tipe: Uuid::nil(),
        kosong: Uuid::nil(),
        barang: Uuid::nil(),
        berkas: Uuid::nil(),
        nota: Uuid::nil(),
        tanggal: Value::Null,
    };
    for (rute, _) in ORGANISASI {
        let (metode, path, _) = s.siapkan(&u, rute).await;
        let path = path.replace("{organisasi}", &a.to_string());
        let isi = s.isian(rute, "owner");
        let melihat = metode == "GET";

        // Delapan hari setelah habis: tujuh hari tenggang sudah lewat.
        sampai(-8).await.expect("berakhir");
        if !melihat && !TETAP_BOLEH.contains(rute) {
            let jawaban = u.kirim(&owner, &metode, &path, isi.clone()).await;
            assert_eq!(jawaban.isi["kode"], "langganan_berakhir", "{rute}");
        }

        u.kirim(&owner, "DELETE", &izin, Value::Null)
            .await
            .harus(204);
        let tanpa = u.kirim(&admin, &metode, &path, isi.clone()).await;
        assert_eq!(tanpa.kode, 404, "{rute} oleh admin tanpa izin");
        u.kirim(&owner, "POST", &izin, json!({"jam": 1}))
            .await
            .harus(204);
        let dibuka = u.kirim(&admin, &metode, &path, isi.clone()).await;
        let mengunduh = rute.ends_with("/ekspor") || rute.ends_with("/laporan/{jenis}");
        let kode = if melihat && !mengunduh { 200 } else { 403 };
        assert_eq!(dibuka.kode, kode, "{rute} oleh admin: {dibuka:?}");
        let catatan: (String, String) =
            sqlx::query_as("SELECT rute, jalur FROM akses_bantuan ORDER BY id DESC LIMIT 1")
                .fetch_one(&u.pool)
                .await
                .expect("tercatat");
        let bentuk = rute.replace("/organisasi/{organisasi}", "");
        let jalur = path.split('?').next().expect("jalur");
        assert_eq!(catatan, (bentuk, jalur.to_owned()));

        // Dijalankan terakhir, karena sasarannya bisa hilang.
        if melihat || TETAP_BOLEH.contains(rute) {
            let jawaban = u.kirim(&owner, &metode, &path, isi).await;
            assert!(
                jawaban.kode.is_success(),
                "{rute} saat terkunci: {jawaban:?}"
            );
        }
    }
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM akses_bantuan")
        .fetch_one(&u.pool)
        .await
        .expect("jumlah");
    assert_eq!(jumlah as usize, ORGANISASI.len());

    // Kamar yang sudah diarsipkan tidak bisa dipulihkan selama terkunci.
    let kamar = s.siapkan(&u, "PUT /arsip").await.2[5];
    let arsip = format!("/organisasi/{a}/kamar/{kamar}/arsip");
    let isi = |ya: bool| json!({"diarsipkan": ya});
    u.kirim(&owner, "PUT", &arsip, isi(true)).await.harus(204);
    u.kirim(&owner, "PUT", &arsip, isi(false)).await.harus(403);

    // Di hari terakhir masa tenggang kosnya masih berjalan penuh.
    sampai(-7).await.expect("tenggang");
    u.kirim(&owner, "PUT", &arsip, isi(false)).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn sesi_orang_lain_tidak_bisa_diakhiri(pool: PgPool) {
    let u = Uji::baru(pool);
    let (a, _) = u.owner("a@kos.id", "Kos A").await;
    let (b, _) = u.owner("b@kos.id", "Kos B").await;
    let id = bantu::id(&u.get(&a, "/auth/sesi").await.harus(200).isi[0]["id"]);
    let path = format!("/auth/sesi/{id}");
    u.kirim(&b, "DELETE", &path, Value::Null).await.harus(404);
    u.kirim(&a, "DELETE", &path, Value::Null).await.harus(204);
    u.get(&a, "/auth/saya").await.harus(401);
}
