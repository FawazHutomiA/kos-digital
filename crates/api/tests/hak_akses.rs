//! Setiap rute dicoba tanpa masuk, dengan akun organisasi lain, dan dengan
//! peran yang salah. Daftar rutenya dibaca dari spesifikasi API, jadi rute baru
//! yang belum tercantum di sini menggagalkan uji.

mod bantu;

use bantu::Uji;
use kos_db::MIGRASI;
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
];

const O: &[&str] = &["owner"];
const OP: &[&str] = &["owner", "penjaga"];
const SEMUA: &[&str] = &["owner", "penjaga", "penghuni"];

const ORGANISASI: &[(&str, &[&str])] = &[
    ("GET /organisasi/{organisasi}/properti", SEMUA),
    ("POST /organisasi/{organisasi}/properti", O),
    ("GET /organisasi/{organisasi}/properti/{properti}", OP),
    ("PUT /organisasi/{organisasi}/properti/{properti}", O),
    ("POST /organisasi/{organisasi}/properti/{properti}/tipe", O),
    ("POST /organisasi/{organisasi}/properti/{properti}/kamar", O),
    ("PUT /organisasi/{organisasi}/tipe/{tipe}", O),
    ("DELETE /organisasi/{organisasi}/tipe/{tipe}", O),
    ("GET /organisasi/{organisasi}/kamar/{kamar}", OP),
    ("PUT /organisasi/{organisasi}/kamar/{kamar}", O),
    ("PUT /organisasi/{organisasi}/kamar/{kamar}/arsip", O),
    ("PUT /organisasi/{organisasi}/barang/{barang}", O),
    ("POST /organisasi/{organisasi}/barang/{barang}/ganti", O),
    ("GET /organisasi/{organisasi}/anggota", O),
    ("PUT /organisasi/{organisasi}/anggota/{anggota}", O),
    ("DELETE /organisasi/{organisasi}/anggota/{anggota}", O),
    (
        "POST /organisasi/{organisasi}/anggota/{anggota}/tautan-sandi",
        O,
    ),
    ("GET /organisasi/{organisasi}/undangan", OP),
    ("POST /organisasi/{organisasi}/undangan", OP),
    ("DELETE /organisasi/{organisasi}/undangan/{undangan}", OP),
    ("GET /organisasi/{organisasi}/riwayat", O),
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
    /// Tipe dari percobaan terakhir, dipakai di isian kamar.
    tipe: Uuid,
}

impl Sasaran {
    /// Sasaran baru untuk setiap percobaan, karena sebagian rute menghapusnya.
    async fn siapkan(&mut self, pool: &PgPool, rute: &str) -> (String, String, Vec<Uuid>) {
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
        let (tipe, kamar, barang): (Uuid, Uuid, Uuid) = sqlx::query_as(
            "WITH t AS (
                 INSERT INTO tipe_kamar (organisasi_id, properti_id, nama, lebar_cm, panjang_cm, harga, barang)
                 SELECT $1, $2, gen_random_uuid()::text, 300, 400, 0, '{ac}' FROM generate_series(1, 2)
                 RETURNING id
             ), k AS (
                 INSERT INTO kamar (organisasi_id, properti_id, tipe_id, nomor, lantai)
                 SELECT $1, $2, max(id::text)::uuid, left(gen_random_uuid()::text, 8), 1 FROM t RETURNING id
             ), b AS (
                 INSERT INTO barang (organisasi_id, kamar_id, jenis) SELECT $1, id, 'ac' FROM k RETURNING id
             )
             SELECT (SELECT min(id::text)::uuid FROM t), k.id, b.id FROM k, b",
        )
        .bind(self.organisasi)
        .bind(self.properti)
        .fetch_one(pool)
        .await
        .expect("sasaran bangunan");
        self.tipe = tipe;
        let (metode, path) = rute.split_once(' ').expect("metode dan path");
        let path = path
            .replace("{anggota}", &anggota.to_string())
            .replace("{undangan}", &undangan.to_string())
            .replace("{properti}", &self.properti.to_string())
            .replace("{tipe}", &tipe.to_string())
            .replace("{kamar}", &kamar.to_string())
            .replace("{barang}", &barang.to_string());
        (
            metode.to_owned(),
            path,
            vec![self.properti, anggota, undangan, tipe, kamar, barang],
        )
    }

    /// Memenuhi isian semua rute sekaligus. Kolom yang tidak dikenal diabaikan API.
    fn isian(&self) -> Value {
        let acak = Uuid::new_v4().to_string();
        json!({
            "nama": acak,
            "properti": [self.properti],
            "lihat_nominal": false,
            "peran": "penghuni",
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
            "tanggal": "2026-01-01",
        })
    }
}

async fn pengguna(u: &Uji, sesi: &str) -> Uuid {
    bantu::id(&u.get(sesi, "/auth/saya").await.harus(200).isi["id"])
}

#[sqlx::test(migrator = "MIGRASI")]
async fn rute_menolak_yang_tidak_berhak(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, a) = u.owner("a@kos.id", "Kos A").await;
    let (owner_b, b) = u.owner("b@kos.id", "Kos B").await;
    let properti = u.properti(&owner, a, "Melati").await;
    let mut sesi = vec![("owner", owner.clone())];
    for (peran, hp) in [("penjaga", "081200000001"), ("penghuni", "081200000002")] {
        let token = u.undang(&owner, a, peran, &[properti]).await;
        let masuk = u.terima(&token, hp).await.harus(204);
        sesi.push((peran, masuk.cookie.expect("masuk")));
    }

    for rute in PRIBADI {
        let (metode, path) = rute.split_once(' ').expect("metode dan path");
        let path = path.replace("{sesi}", &Uuid::now_v7().to_string());
        let jawaban = u.kirim("", metode, &path, json!({"token": "x", "nama": "x"}));
        assert_eq!(jawaban.await.kode, 401, "{rute} tanpa masuk");
    }

    for (rute, boleh) in ORGANISASI {
        let mut milik_a = Sasaran {
            organisasi: a,
            properti,
            pembuat: pengguna(&u, &owner).await,
            tipe: Uuid::nil(),
        };
        let ke =
            |path: &str, organisasi: Uuid| path.replace("{organisasi}", &organisasi.to_string());
        let (metode, path, id_a) = milik_a.siapkan(&u.pool, rute).await;
        let isi = milik_a.isian();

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
            let (metode, path, _) = milik_a.siapkan(&u.pool, rute).await;
            let jawaban = u.kirim(sesi, &metode, &ke(&path, a), milik_a.isian()).await;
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
