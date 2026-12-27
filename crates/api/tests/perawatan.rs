//! Keluhan dari laporan sampai selesai, servis, saran ganti, dan pengeluaran.

mod bantu;

use bantu::{PNG, Uji, id};
use jiff::{Timestamp, ToSpan, tz::Offset};
use kos_db::{MIGRASI, berkas::berkas_lepas};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Tanggal di zona WIB, digeser sekian hari.
fn hari(geser: i64) -> String {
    let ini = Offset::constant(7).to_datetime(Timestamp::now()).date();
    ini.saturating_add(geser.days()).to_string()
}

struct Kos {
    u: Uji,
    owner: String,
    penjaga: String,
    penghuni: String,
    pangkal: String,
    properti: Uuid,
    /// Kamar 101 milik penghuni, kamar 102 kosong.
    kamar: Vec<Uuid>,
    ac: Uuid,
}

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let pangkal = format!("/organisasi/{organisasi}");
        let path = format!("{pangkal}/properti");
        let isi = bantu::panduan("Melati", 1, 2);
        let properti = u.kirim(&owner, "POST", &path, isi).await.harus(201);
        let properti = id(&properti.isi["id"]);
        let b = u
            .get(&owner, &format!("{path}/{properti}"))
            .await
            .harus(200);
        let kamar: Vec<Uuid> = (0..2).map(|i| id(&b.isi["kamar"][i]["id"])).collect();
        let token = u.undang(&owner, organisasi, "penjaga", &[properti]).await;
        let penjaga = u.terima(&token, "081200000001").await.harus(204);
        let penghuni = u
            .penghuni(&owner, organisasi, properti, "081200000002")
            .await;
        // Barang di panduan belum punya tanggal pasang, jadi servis lama boleh dicatat.
        let r = u
            .get(&owner, &format!("{pangkal}/kamar/{}", kamar[0]))
            .await
            .harus(200);
        let barang = r.isi["barang"].as_array().expect("barang");
        let ac = barang.iter().find(|b| b["jenis"] == "ac").expect("AC");
        let ac = id(&ac["id"]);
        sqlx::query("UPDATE barang SET dipasang = NULL")
            .execute(&u.pool)
            .await
            .expect("tanpa tanggal pasang");
        Self {
            owner,
            penjaga: penjaga.cookie.expect("masuk"),
            penghuni,
            pangkal,
            properti,
            kamar,
            ac,
            u,
        }
    }

    async fn kirim(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> bantu::Jawaban {
        let path = format!("{}{path}", self.pangkal);
        self.u.kirim(sesi, metode, &path, isi).await
    }

    async fn get(&self, sesi: &str, path: &str) -> Value {
        let jawaban = self.kirim(sesi, "GET", path, Value::Null).await;
        jawaban.harus(200).isi
    }

    fn laporan(&self) -> Value {
        json!({
            "kunci": Uuid::new_v4(), "properti": self.properti, "kamar": self.kamar[0],
            "barang": self.ac, "isi": "AC menetes", "foto": [],
        })
    }

    async fn lapor(&self) -> Uuid {
        let jawaban = self.kirim(&self.penghuni, "POST", "/keluhan", self.laporan());
        id(&jawaban.await.harus(201).isi["id"])
    }

    async fn langkah(&self, sesi: &str, keluhan: Uuid, langkah: &str, catatan: Value) -> u16 {
        let path = format!("/keluhan/{keluhan}/langkah");
        let isi = json!({"langkah": langkah, "catatan": catatan});
        self.kirim(sesi, "POST", &path, isi).await.kode.as_u16()
    }

    async fn unggah(&self, sesi: &str, isi: &[u8]) -> bantu::Jawaban {
        let path = format!("{}/properti/{}/berkas", self.pangkal, self.properti);
        self.u.unggah(sesi, &path, isi).await
    }

    fn servis(geser: i64, jumlah: i64) -> Value {
        json!({
            "kunci": Uuid::new_v4(), "tanggal": hari(geser), "jumlah": jumlah,
            "catatan": "Cuci AC", "berkas": null, "keluhan": null,
        })
    }

    async fn catat_servis(&self, sesi: &str, isi: Value) -> bantu::Jawaban {
        let path = format!("/barang/{}/servis", self.ac);
        self.kirim(sesi, "POST", &path, isi).await
    }

    async fn saran(&self) -> usize {
        let saran = self.get(&self.owner, "/saran-ganti").await;
        saran.as_array().expect("daftar").len()
    }

    async fn harga_ac(&self, harga: i64) {
        let path = format!("/properti/{}/harga-barang", self.properti);
        let isi = json!([{"jenis": "ac", "harga": harga}]);
        self.kirim(&self.owner, "PUT", &path, isi).await.harus(204);
    }
}

#[sqlx::test(migrator = "MIGRASI")]
async fn keluhan_dari_laporan_sampai_dibuka_lagi(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let laporan = k.laporan();
    let a = k
        .kirim(&k.penghuni, "POST", "/keluhan", laporan.clone())
        .await;
    let b = k
        .kirim(&k.penghuni, "POST", "/keluhan", laporan.clone())
        .await;
    let q = id(&a.harus(201).isi["id"]);
    assert_eq!(q, id(&b.harus(201).isi["id"]), "terkirim dua kali");
    // Kunci orang lain tidak membocorkan laporannya.
    k.kirim(&k.penjaga, "POST", "/keluhan", laporan)
        .await
        .harus(409);

    let bangunan = k
        .get(&k.penjaga, &format!("/properti/{}", k.properti))
        .await;
    assert_eq!(bangunan["kamar"][0]["keluhan"], 1);

    assert_eq!(
        k.langkah(&k.penghuni, q, "kerjakan", Value::Null).await,
        403
    );
    assert_eq!(k.langkah(&k.penjaga, q, "kerjakan", Value::Null).await, 204);
    assert_eq!(k.langkah(&k.penjaga, q, "kerjakan", Value::Null).await, 409);
    assert_eq!(
        k.langkah(&k.penjaga, q, "selesaikan", json!("Selang diganti"))
            .await,
        204
    );
    // Penjaga belum boleh menutup sebelum pelapor sempat menjawab.
    assert_eq!(k.langkah(&k.penjaga, q, "tutup", Value::Null).await, 409);
    assert_eq!(k.langkah(&k.penghuni, q, "tutup", Value::Null).await, 204);
    let bangunan = k
        .get(&k.penjaga, &format!("/properti/{}", k.properti))
        .await;
    assert_eq!(bangunan["kamar"][0]["keluhan"], 0);

    assert_eq!(
        k.langkah(&k.penghuni, q, "buka_lagi", json!("  ")).await,
        422
    );
    assert_eq!(
        k.langkah(&k.penghuni, q, "buka_lagi", json!("Menetes lagi"))
            .await,
        204
    );
    let r = k.get(&k.penghuni, &format!("/keluhan/{q}")).await;
    let status: Vec<_> = r["riwayat"]
        .as_array()
        .expect("riwayat")
        .iter()
        .map(|l| l["status"].as_str().expect("status"))
        .collect();
    let harapan = [
        "baru",
        "dikerjakan",
        "menunggu_konfirmasi",
        "selesai",
        "baru",
    ];
    assert_eq!(status, harapan);
    assert_eq!(r["keluhan"]["langkah"], json!(["tutup"]));

    // Tiga hari tanpa jawaban, penjaga boleh menutup.
    assert_eq!(
        k.langkah(&k.penjaga, q, "selesaikan", Value::Null).await,
        204
    );
    sqlx::query("UPDATE keluhan SET berubah_pada = now() - interval '73 hours'")
        .execute(&k.u.pool)
        .await
        .expect("mundurkan");
    assert_eq!(k.langkah(&k.penjaga, q, "tutup", Value::Null).await, 204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penghuni_hanya_melihat_dan_melapor_miliknya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let mut isi = k.laporan();
    isi["kamar"] = json!(k.kamar[1]);
    isi["barang"] = Value::Null;
    k.kirim(&k.penghuni, "POST", "/keluhan", isi.clone())
        .await
        .harus(404);
    let q = k
        .kirim(&k.penjaga, "POST", "/keluhan", isi)
        .await
        .harus(201);
    let q = id(&q.isi["id"]);
    k.kirim(&k.penghuni, "GET", &format!("/keluhan/{q}"), Value::Null)
        .await
        .harus(404);
    assert_eq!(k.langkah(&k.penghuni, q, "tutup", Value::Null).await, 404);
    let daftar = k.get(&k.penghuni, "/keluhan").await;
    assert_eq!(daftar["keluhan"], json!([]));

    // Area bersama boleh dilaporkan siapa saja yang tinggal di sana.
    let mut isi = k.laporan();
    isi["kamar"] = Value::Null;
    k.kirim(&k.penghuni, "POST", "/keluhan", isi.clone())
        .await
        .harus(422);
    isi["barang"] = Value::Null;
    k.kirim(&k.penghuni, "POST", "/keluhan", isi)
        .await
        .harus(201);

    // Penjaga yang tidak ditugaskan di properti ini tidak melihat apa pun.
    sqlx::query("DELETE FROM penugasan")
        .execute(&k.u.pool)
        .await
        .expect("lepas tugas");
    k.kirim(&k.penjaga, "GET", &format!("/keluhan/{q}"), Value::Null)
        .await
        .harus(404);
    k.catat_servis(&k.penjaga, Kos::servis(0, 1000))
        .await
        .harus(404);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn foto_hanya_gambar_atau_pdf_dan_perlu_hak_akses(pool: PgPool) {
    let k = Kos::baru(pool).await;
    for palsu in [&b"<svg onload=alert(1)>"[..], b"GIF89a", b"MZ"] {
        k.unggah(&k.penghuni, palsu).await.harus(422);
    }
    let foto = id(&k.unggah(&k.penghuni, PNG).await.harus(201).isi["id"]);
    // Berkas unggahan orang lain tidak bisa dilampirkan.
    let mut isi = k.laporan();
    isi["foto"] = json!([foto]);
    k.kirim(&k.penjaga, "POST", "/keluhan", isi.clone())
        .await
        .harus(422);
    let q = k
        .kirim(&k.penghuni, "POST", "/keluhan", isi)
        .await
        .harus(201);
    let q = id(&q.isi["id"]);
    // Yang sudah dipakai tidak bisa dipakai lagi.
    let mut lagi = k.laporan();
    lagi["foto"] = json!([foto]);
    k.kirim(&k.penghuni, "POST", "/keluhan", lagi)
        .await
        .harus(422);

    let path = format!("{}/keluhan/{q}/foto/{foto}", k.pangkal);
    for sesi in [&k.owner, &k.penjaga, &k.penghuni] {
        let (kode, jenis, isi) = k.u.unduh(sesi, &path).await;
        assert_eq!(
            (kode, jenis.as_str(), isi.as_slice()),
            (200, "image/png", PNG)
        );
    }
    assert_eq!(k.u.unduh("", &path).await.0, 401);
    let (asing, _) = k.u.owner("b@kos.id", "Kos B").await;
    assert_eq!(k.u.unduh(&asing, &path).await.0, 404);
    // Foto keluhan lain tidak bisa dibuka lewat keluhan sendiri.
    let lain = k.lapor().await;
    let path = format!("{}/keluhan/{lain}/foto/{foto}", k.pangkal);
    assert_eq!(k.u.unduh(&k.penghuni, &path).await.0, 404);

    // Pembersihan harian hanya membuang yang tidak pernah dipakai.
    let nota = id(&k.unggah(&k.penjaga, PNG).await.harus(201).isi["id"]);
    let mut servis = Kos::servis(0, 1000);
    servis["berkas"] = json!(nota);
    k.catat_servis(&k.penjaga, servis).await.harus(201);
    let lepas = id(&k.unggah(&k.penghuni, PNG).await.harus(201).isi["id"]);
    sqlx::query("UPDATE berkas SET dibuat_pada = now() - interval '2 days'")
        .execute(&k.u.pool)
        .await
        .expect("mundurkan");
    let dibuang = berkas_lepas(&k.u.pool).await.expect("cari");
    assert_eq!(dibuang.len(), 1);
    assert_eq!(dibuang[0].0, lepas);
    assert!(dibuang[0].1.ends_with(&lepas.to_string()));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn biaya_servis_terhitung_sekali(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let q = k.lapor().await;
    let mut isi = Kos::servis(0, 150_000);
    isi["keluhan"] = json!(q);
    // Penjaga wajib melampirkan nota, owner tidak.
    k.catat_servis(&k.penjaga, isi.clone()).await.harus(422);
    let nota = id(&k.unggah(&k.penjaga, PNG).await.harus(201).isi["id"]);
    isi["berkas"] = json!(nota);
    let a = k.catat_servis(&k.penjaga, isi.clone()).await.harus(201);
    let b = k.catat_servis(&k.penjaga, isi.clone()).await.harus(201);
    assert_eq!(a.isi, b.isi, "tombol tertekan dua kali");
    isi["jumlah"] = json!(1);
    k.catat_servis(&k.penjaga, isi).await.harus(409);

    let umum = |kategori: &str| {
        json!({
            "kunci": Uuid::new_v4(), "properti": k.properti, "kategori": kategori,
            "tanggal": hari(0), "jumlah": 200_000, "catatan": "Token listrik", "berkas": null,
        })
    };
    // Servis hanya lewat barangnya, supaya tidak tercatat di dua tempat.
    k.kirim(&k.owner, "POST", "/pengeluaran", umum("servis"))
        .await
        .harus(422);
    k.kirim(&k.owner, "POST", "/pengeluaran", umum("listrik"))
        .await
        .harus(201);

    let buku = k.get(&k.owner, "/pengeluaran").await;
    assert_eq!(buku["jumlah"], 350_000);
    assert_eq!(buku["pengeluaran"].as_array().expect("daftar").len(), 2);
    let r = k.get(&k.penjaga, &format!("/keluhan/{q}")).await;
    assert_eq!(r["servis"][0]["jumlah"], 150_000);
    let r = k.get(&k.penghuni, &format!("/keluhan/{q}")).await;
    assert_eq!(r["servis"], json!([]), "penghuni tidak melihat biaya");
    let r = k.get(&k.penghuni, &format!("/kamar/{}", k.kamar[0])).await;
    assert!(
        r["barang"]
            .as_array()
            .expect("barang")
            .iter()
            .all(|b| b["perawatan"].is_null())
    );

    // Yang dibatalkan hilang dari jumlah dan riwayat barang, tetapi tetap terlihat.
    let path = format!("/pengeluaran/{}/batalkan", id(&a.isi["id"]));
    let alasan = json!({"alasan": "Salah kamar"});
    k.kirim(&k.owner, "POST", &path, alasan.clone())
        .await
        .harus(204);
    k.kirim(&k.owner, "POST", &path, alasan).await.harus(409);
    let buku = k.get(&k.owner, "/pengeluaran").await;
    assert_eq!(buku["jumlah"], 200_000);
    assert_eq!(buku["pengeluaran"].as_array().expect("daftar").len(), 2);
    k.kirim(&k.owner, "GET", "/pengeluaran?bulan=2026-13", Value::Null)
        .await
        .harus(422);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn saran_ganti_tepat_di_batasnya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    // Yang ini lebih dari 365 hari, jadi tidak pernah dihitung.
    for isi in [
        (-366, 3_000_000),
        (-365, 500_000),
        (-10, 500_000),
        (0, 400_000),
    ] {
        k.catat_servis(&k.owner, Kos::servis(isi.0, isi.1))
            .await
            .harus(201);
    }
    assert_eq!(k.saran().await, 0, "harga baru belum diisi");
    k.harga_ac(4_000_000).await;
    assert_eq!(k.saran().await, 0, "tepat 35% belum");
    k.harga_ac(3_999_999).await;
    assert_eq!(k.saran().await, 1, "lebih dari 35%");
    let r = k.get(&k.penjaga, &format!("/kamar/{}", k.kamar[0])).await;
    let ac = r["barang"]
        .as_array()
        .expect("barang")
        .iter()
        .find(|b| b["jenis"] == "ac");
    let p = &ac.expect("AC")["perawatan"];
    assert_eq!(p["saran_ganti"], true);
    assert_eq!(
        (&p["kali_setahun"], &p["biaya_setahun"]),
        (&json!(3), &json!(1_400_000))
    );
    assert_eq!(p["servis"].as_array().expect("servis").len(), 4);
    k.catat_servis(&k.owner, Kos::servis(1, 1000))
        .await
        .harus(422);
}
