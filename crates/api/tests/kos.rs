//! Properti, tipe kamar, kamar, dan barang.

mod bantu;

use bantu::{Jawaban, Uji, id, panduan};
use kos_db::MIGRASI;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Satu owner dengan satu properti.
struct Kos {
    u: Uji,
    sesi: String,
    organisasi: Uuid,
    properti: Uuid,
}

impl Kos {
    async fn baru(pool: PgPool, lantai: i16, per_lantai: i16) -> Self {
        let u = Uji::baru(pool);
        let (sesi, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let path = format!("/organisasi/{organisasi}/properti");
        let isi = panduan("Melati", lantai, per_lantai);
        let jawaban = u.kirim(&sesi, "POST", &path, isi).await.harus(201);
        Self {
            properti: id(&jawaban.isi["id"]),
            u,
            sesi,
            organisasi,
        }
    }

    async fn kirim(&self, metode: &str, path: &str, isi: Value) -> Jawaban {
        let path = format!("/organisasi/{}{path}", self.organisasi);
        self.u.kirim(&self.sesi, metode, &path, isi).await
    }

    async fn bangunan(&self) -> Value {
        let path = format!("/properti/{}", self.properti);
        self.kirim("GET", &path, Value::Null).await.harus(200).isi
    }

    async fn kamar(&self, nomor: &str) -> Uuid {
        let b = self.bangunan().await;
        let cocok = b["kamar"]
            .as_array()
            .and_then(|d| d.iter().find(|k| k["nomor"] == nomor));
        id(&cocok.unwrap_or_else(|| panic!("tidak ada kamar {nomor}"))["id"])
    }

    async fn buka(&self, kamar: Uuid) -> Value {
        let path = format!("/kamar/{kamar}");
        self.kirim("GET", &path, Value::Null).await.harus(200).isi
    }

    async fn tipe(&self, nama: &str, harga: i64, barang: &[&str]) -> Uuid {
        let isi = json!({"nama": nama, "lebar_cm": 300, "panjang_cm": 400, "harga": harga, "barang": barang});
        let path = format!("/properti/{}/tipe", self.properti);
        id(&self.kirim("POST", &path, isi).await.harus(201).isi["id"])
    }

    async fn atur_kamar(&self, kamar: Uuid, nomor: &str, tipe: Uuid) -> Jawaban {
        let isi = json!({"nomor": nomor, "lantai": 1, "tipe": tipe, "harga_khusus": null});
        self.kirim("PUT", &format!("/kamar/{kamar}"), isi).await
    }

    async fn tambah(&self, lantai: i16, tipe: Uuid, nomor: &[&str]) -> Jawaban {
        let isi = json!({"lantai": lantai, "tipe": tipe, "daftar_nomor": nomor});
        let path = format!("/properti/{}/kamar", self.properti);
        self.kirim("POST", &path, isi).await
    }
}

/// Barang dengan jenis ini, yang masih terpasang atau yang sudah dilepas.
fn barang(kamar: &Value, jenis: &str, terpasang: bool) -> Vec<Value> {
    let semua = kamar["barang"].as_array().expect("daftar barang");
    semua
        .iter()
        .filter(|b| b["jenis"] == jenis && b["dilepas"].is_null() == terpasang)
        .cloned()
        .collect()
}

#[track_caller]
fn salah(jawaban: Jawaban, kolom: &str, isi_pesan: &str) {
    let jawaban = jawaban.harus(422);
    assert_eq!(jawaban.isi["kolom"], kolom, "{jawaban:?}");
    assert!(jawaban.teks("pesan").contains(isi_pesan), "{jawaban:?}");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn panduan_awal_membuat_tiga_lantai_empat_kamar(pool: PgPool) {
    let k = Kos::baru(pool, 3, 4).await;
    let b = k.bangunan().await;
    let kamar = b["kamar"].as_array().expect("kamar");
    let nomor: Vec<_> = kamar.iter().filter_map(|k| k["nomor"].as_str()).collect();
    assert_eq!(
        nomor,
        [
            "101", "102", "103", "104", "201", "202", "203", "204", "301", "302", "303", "304"
        ]
    );
    assert_eq!(b["jumlah_lantai"], 3);
    assert_eq!(kamar[11]["lantai"], 3);
    assert_eq!(kamar[11]["harga"], 1_000_000);
    assert_eq!(b["tipe"][0]["nama"], "Standar");

    let isi = k.buka(id(&kamar[0]["id"])).await;
    assert_eq!(barang(&isi, "ac", true).len(), 1);
    assert_eq!(barang(&isi, "kasur", true).len(), 1);
    assert!(barang(&isi, "ac", true)[0]["dipasang"].is_null());

    let daftar = k.kirim("GET", "/properti", Value::Null).await.harus(200);
    assert_eq!(daftar.isi[0]["jumlah_kamar"], 12);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn isian_di_luar_batas_ditolak_dengan_kolomnya(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    for (kolom, nilai, pesan) in [
        ("nama", json!(" "), "Isi nama"),
        ("nama", json!("melati"), "Sudah ada properti"),
        ("jumlah_lantai", json!(7), "1 sampai 6"),
        ("kamar_per_lantai", json!(31), "0 sampai 30"),
        ("lebar_cm", json!(239), "2,4 sampai 6"),
        ("panjang_cm", json!(701), "2,4 sampai 7"),
        ("harga", json!(-1), "Isi harga"),
    ] {
        let mut isi = panduan("Mawar", 2, 2);
        isi[kolom] = nilai;
        salah(k.kirim("POST", "/properti", isi).await, kolom, pesan);
    }
    let isi = panduan("Mawar", 6, 17);
    let penuh = k.kirim("POST", "/properti", isi).await;
    salah(penuh, "kamar_per_lantai", "100 kamar");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn nomor_ganda_ditolak(pool: PgPool) {
    let k = Kos::baru(pool, 1, 2).await;
    let tipe = id(&k.bangunan().await["tipe"][0]["id"]);
    salah(
        k.tambah(1, tipe, &["103", "102"]).await,
        "daftar_nomor",
        "102 sudah dipakai",
    );
    salah(
        k.tambah(1, tipe, &["A1", "a1"]).await,
        "daftar_nomor",
        "a1 ditulis lebih dari sekali",
    );
    salah(k.tambah(2, tipe, &["201"]).await, "lantai", "1 lantai");
    salah(
        k.tambah(1, tipe, &[]).await,
        "daftar_nomor",
        "paling sedikit",
    );
    k.tambah(1, tipe, &["A1", "A2"]).await.harus(204);

    let a1 = k.kamar("A1").await;
    salah(k.atur_kamar(a1, "a2", tipe).await, "nomor", "sudah dipakai");
    salah(k.atur_kamar(a1, "1/2", tipe).await, "nomor", "huruf, angka");
    k.atur_kamar(a1, "a1", tipe).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn seratus_kamar_adalah_batasnya(pool: PgPool) {
    let k = Kos::baru(pool, 5, 20).await;
    let tipe = id(&k.bangunan().await["tipe"][0]["id"]);
    let penuh = k.tambah(1, tipe, &["X1"]).await;
    salah(penuh, "daftar_nomor", "100 kamar");

    // Kamar di arsip tidak dihitung, tetapi tidak bisa kembali bila sudah penuh.
    let kamar = k.kamar("101").await;
    let arsip = format!("/kamar/{kamar}/arsip");
    k.kirim("PUT", &arsip, json!({"diarsipkan": true}))
        .await
        .harus(204);
    k.tambah(1, tipe, &["X1"]).await.harus(204);
    k.kirim("PUT", &arsip, json!({"diarsipkan": false}))
        .await
        .harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn mengganti_tipe_menyimpan_riwayat_barang(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    let kamar = k.kamar("101").await;
    let ber_ac = id(&k.bangunan().await["tipe"][0]["id"]);
    let kipas = k.tipe("Kipas", 800_000, &["kasur", "kipas"]).await;
    let semula = k.buka(kamar).await;
    let ac = barang(&semula, "ac", true)[0].clone();
    let path_ac = format!("/barang/{}", id(&ac["id"]));
    k.kirim("PUT", &path_ac, json!({"dipasang": "2024-05-01"}))
        .await
        .harus(204);

    k.atur_kamar(kamar, "101", kipas).await.harus(204);
    let isi = k.buka(kamar).await;
    assert_eq!(barang(&isi, "kipas", true).len(), 1);
    assert_eq!(barang(&isi, "kasur", true), barang(&semula, "kasur", true));
    assert!(barang(&isi, "ac", true).is_empty());
    let lama = barang(&isi, "ac", false);
    assert_eq!(lama[0]["id"], ac["id"]);
    assert_eq!(lama[0]["dipasang"], "2024-05-01");
    assert_eq!(lama[0]["dilepas"], isi["hari_ini"]);
    k.kirim("PUT", &path_ac, json!({"dipasang": null}))
        .await
        .harus(409);

    // Dikembalikan pada hari yang sama: barang semula, bukan barang baru.
    k.atur_kamar(kamar, "101", ber_ac).await.harus(204);
    let isi = k.buka(kamar).await;
    assert_eq!(barang(&isi, "ac", true)[0]["id"], ac["id"]);
    assert_eq!(barang(&isi, "ac", true)[0]["dipasang"], "2024-05-01");

    // Dikembalikan di hari lain: barang baru, dan yang lama tetap di riwayat.
    k.atur_kamar(kamar, "101", kipas).await.harus(204);
    sqlx::query(
        "UPDATE barang SET dilepas = dilepas - 1 WHERE dilepas IS NOT NULL AND jenis = 'ac'",
    )
    .execute(&k.u.pool)
    .await
    .expect("mundurkan tanggal");
    k.atur_kamar(kamar, "101", ber_ac).await.harus(204);
    let isi = k.buka(kamar).await;
    assert_ne!(barang(&isi, "ac", true)[0]["id"], ac["id"]);
    assert_eq!(barang(&isi, "ac", false)[0]["id"], ac["id"]);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn daftar_barang_tipe_berlaku_di_kamarnya(pool: PgPool) {
    let k = Kos::baru(pool, 1, 2).await;
    let tipe = id(&k.bangunan().await["tipe"][0]["id"]);
    let (satu, dua) = (k.kamar("101").await, k.kamar("102").await);
    let arsip = format!("/kamar/{dua}/arsip");
    k.kirim("PUT", &arsip, json!({"diarsipkan": true}))
        .await
        .harus(204);

    let isi = json!({"nama": "Standar", "lebar_cm": 350, "panjang_cm": 400, "harga": 1_200_000,
        "barang": ["kasur", "lampu", "lampu"]});
    let path = format!("/tipe/{tipe}");
    k.kirim("PUT", &path, isi).await.harus(204);

    let isi = k.buka(satu).await;
    assert_eq!(isi["harga"], 1_200_000);
    assert_eq!(barang(&isi, "lampu", true).len(), 1);
    assert_eq!(barang(&isi, "ac", false).len(), 1);
    // Kamar di arsip dibekukan sampai dipulihkan.
    assert_eq!(barang(&k.buka(dua).await, "ac", true).len(), 1);
    k.atur_kamar(dua, "102", tipe).await.harus(409);
    k.kirim("PUT", &arsip, json!({"diarsipkan": false}))
        .await
        .harus(204);
    assert_eq!(barang(&k.buka(dua).await, "lampu", true).len(), 1);

    k.kirim("DELETE", &path, Value::Null).await.harus(409);
    let bebas = k.tipe("Bebas", 0, &[]).await;
    let hapus = format!("/tipe/{bebas}");
    k.kirim("DELETE", &hapus, Value::Null).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn ganti_barang_mencatat_yang_lama(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    let kamar = k.kamar("101").await;
    let isi = k.buka(kamar).await;
    let ac = id(&barang(&isi, "ac", true)[0]["id"]);
    let (atur, ganti) = (format!("/barang/{ac}"), format!("/barang/{ac}/ganti"));
    let besok = "2999-01-01";
    salah(
        k.kirim("PUT", &atur, json!({"dipasang": besok})).await,
        "dipasang",
        "belum lewat",
    );
    k.kirim("PUT", &atur, json!({"dipasang": "2020-01-10"}))
        .await
        .harus(204);
    salah(
        k.kirim("POST", &ganti, json!({"tanggal": "2020-01-09"}))
            .await,
        "tanggal",
        "sebelum barang lama",
    );
    let baru = k.kirim("POST", &ganti, json!({"tanggal": "2025-03-04"}));
    let baru = id(&baru.await.harus(201).isi["id"]);

    let isi = k.buka(kamar).await;
    assert_eq!(id(&barang(&isi, "ac", true)[0]["id"]), baru);
    assert_eq!(barang(&isi, "ac", true)[0]["dipasang"], "2025-03-04");
    assert_eq!(barang(&isi, "ac", false)[0]["dilepas"], "2025-03-04");
    k.kirim("POST", &ganti, json!({"tanggal": "2025-03-04"}))
        .await
        .harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn lantai_yang_masih_berisi_tidak_bisa_dihapus(pool: PgPool) {
    let k = Kos::baru(pool, 2, 1).await;
    let path = format!("/properti/{}", k.properti);
    let isi =
        |lantai: i16| json!({"nama": "Melati", "zona_waktu": "wita", "jumlah_lantai": lantai});
    salah(
        k.kirim("PUT", &path, isi(1)).await,
        "jumlah_lantai",
        "lantai 2",
    );
    let kamar = k.kamar("201").await;
    let arsip = format!("/kamar/{kamar}/arsip");
    k.kirim("PUT", &arsip, json!({"diarsipkan": true}))
        .await
        .harus(204);
    k.kirim("PUT", &path, isi(1)).await.harus(204);
    assert_eq!(k.bangunan().await["zona_waktu"], "wita");
    k.kirim("PUT", &arsip, json!({"diarsipkan": false}))
        .await
        .harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penjaga_melihat_properti_tugasnya_tanpa_harga(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    let mawar = k.u.properti(&k.sesi, k.organisasi, "Mawar").await;
    let token =
        k.u.undang(&k.sesi, k.organisasi, "penjaga", &[k.properti])
            .await;
    let penjaga = k.u.terima(&token, "081200000001").await.harus(204);
    let penjaga = penjaga.cookie.expect("masuk");
    let alamat = |path: String| format!("/organisasi/{}{path}", k.organisasi);
    let (tugas, lain) = (
        alamat(format!("/properti/{}", k.properti)),
        alamat(format!("/properti/{mawar}")),
    );
    let kamar = k.kamar("101").await;
    let path_kamar = alamat(format!("/kamar/{kamar}"));

    let isi = k.u.get(&penjaga, &tugas).await.harus(200).isi;
    assert!(isi["kamar"][0]["harga"].is_null() && isi["tipe"][0]["harga"].is_null());
    let isi = k.u.get(&penjaga, &path_kamar).await.harus(200).isi;
    assert!(isi["harga"].is_null() && isi["tipe"]["harga"].is_null());
    k.u.get(&penjaga, &lain).await.harus(404);

    // Kamar di properti yang tidak ditugaskan juga tertutup.
    let b = k.u.get(&k.sesi, &lain).await.harus(200).isi;
    let asing = alamat(format!("/kamar/{}", id(&b["kamar"][0]["id"])));
    k.u.get(&penjaga, &asing).await.harus(404);

    let anggota = k.u.anggota(&k.sesi, k.organisasi, "081200000001").await;
    let izin = json!({"properti": [k.properti], "lihat_nominal": true});
    k.kirim("PUT", &format!("/anggota/{anggota}"), izin)
        .await
        .harus(204);
    let isi = k.u.get(&penjaga, &tugas).await.harus(200).isi;
    assert_eq!(isi["kamar"][0]["harga"], 1_000_000);
}

/// Tipe milik properti lain di organisasi yang sama juga tidak boleh dipakai.
#[sqlx::test(migrator = "MIGRASI")]
async fn tipe_properti_lain_tidak_bisa_dipakai(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    let mawar = k.u.properti(&k.sesi, k.organisasi, "Mawar").await;
    let path = format!("/properti/{mawar}");
    let b = k.kirim("GET", &path, Value::Null).await.harus(200).isi;
    let asing = id(&b["tipe"][0]["id"]);
    k.tambah(1, asing, &["105"]).await.harus(404);
    let kamar = k.kamar("101").await;
    k.atur_kamar(kamar, "101", asing).await.harus(404);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn nomor_sama_yang_datang_bersamaan_hanya_satu_yang_masuk(pool: PgPool) {
    let k = Kos::baru(pool, 1, 1).await;
    let tipe = id(&k.bangunan().await["tipe"][0]["id"]);
    let (a, b) = tokio::join!(
        k.tambah(1, tipe, &["150", "151"]),
        k.tambah(1, tipe, &["151", "152"]),
    );
    let mut kode = [a.kode.as_u16(), b.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 422]);
}
