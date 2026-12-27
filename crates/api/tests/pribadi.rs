//! Salinan dan penghapusan data pribadi, dan penutupan kos.

mod bantu;

use std::collections::HashSet;

use bantu::{PNG, SANDI, Uji, id};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{MIGRASI, berkas::letak_berkas, penutupan};
use kos_domain::kos::Zona;
use kos_worker::{Lingkungan, harian, siapkan_antrean};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const HP: &str = "081299998888";

fn hari_ini() -> Date {
    Zona::Wib.tanggal(Timestamp::now())
}

/// Satu kos dengan penghuni berakun yang sudah membayar dan melapor.
struct Kos {
    u: Uji,
    owner: String,
    penghuni: String,
    organisasi: Uuid,
    pangkal: String,
    kontrak: Uuid,
    /// Letak bukti transfernya di penyimpanan.
    bukti: String,
}

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let properti = u.properti(&owner, organisasi, "Melati").await;
        let kontrak = u.kontrak(&owner, organisasi, properti).await;
        let token = u.undang_penghuni(&owner, organisasi, kontrak).await;
        let isi =
            json!({"token": token, "nama": "Sari Dewi", "identitas": HP, "kata_sandi": SANDI});
        let masuk = u.kirim("", "POST", "/undangan/terima", isi).await;
        let penghuni = masuk.harus(204).cookie.expect("masuk");
        let pangkal = format!("/organisasi/{organisasi}");
        let path = format!("{pangkal}/kontrak/{kontrak}");
        let bukti = u.unggah(&penghuni, &format!("{path}/berkas"), PNG).await;
        let bukti = id(&bukti.harus(201).isi["id"]);
        let isi = json!({
            "kunci": Uuid::new_v4(), "jumlah": 1_000_000, "tanggal": "2026-02-01",
            "metode": "transfer", "berkas": bukti,
        });
        u.kirim(&penghuni, "POST", &format!("{path}/pembayaran"), isi)
            .await
            .harus(201);
        let isi = json!({
            "properti": properti, "kamar": null, "barang": null, "kunci": Uuid::new_v4(),
            "isi": "Lampu lorong mati", "foto": [],
        });
        u.kirim(&penghuni, "POST", &format!("{pangkal}/keluhan"), isi)
            .await
            .harus(201);
        Self {
            u,
            owner,
            penghuni,
            organisasi,
            pangkal,
            kontrak,
            bukti: letak_berkas(organisasi, bukti),
        }
    }

    async fn rincian(&self) -> Value {
        let path = format!("{}/kontrak/{}", self.pangkal, self.kontrak);
        self.u.get(&self.owner, &path).await.harus(200).isi
    }

    fn lingkungan(&self) -> Lingkungan {
        Lingkungan {
            pool: self.u.pool.clone(),
            gudang: self.u.gudang.clone(),
            pengirim: self.u.pengirim.clone(),
            midtrans: self.u.midtrans.clone(),
            database: None,
        }
    }

    /// Setiap isi database yang masih memuat teks ini.
    async fn cari(&self, teks: &str) -> Vec<String> {
        let kolom: Vec<(String, String)> = sqlx::query_as(
            "SELECT table_name::text, column_name::text FROM information_schema.columns
             WHERE table_schema = 'public' AND data_type = 'text'",
        )
        .fetch_all(&self.u.pool)
        .await
        .expect("kolom");
        let mut ketemu = Vec::new();
        for (t, k) in kolom {
            let ada: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT EXISTS (SELECT FROM {t} WHERE strpos({k}, $1) > 0)"
            )))
            .bind(teks)
            .fetch_one(&self.u.pool)
            .await
            .expect("cari");
            if ada {
                ketemu.push(format!("{t}.{k}"));
            }
        }
        ketemu
    }
}

#[sqlx::test(migrator = "MIGRASI")]
async fn salinan_hanya_berisi_data_sendiri(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let isi = k.u.get(&k.penghuni, "/akun/salinan").await.harus(200).isi;
    assert_eq!(isi["akun"]["nomor_hp"], "+6281299998888");
    assert_eq!(isi["keanggotaan"][0]["kos"], "Kos A");
    let kontrak = &isi["penghuni"][0]["kontrak"][0];
    assert_eq!(kontrak["kamar"], "101");
    assert_eq!(kontrak["pembayaran"][0]["jumlah"], 1_000_000);
    assert_eq!(isi["keluhan"][0]["isi"], "Lampu lorong mati");
    let teks = isi.to_string();
    for rahasia in ["a@kos.id", "argon2", "kata_sandi", "token"] {
        assert!(!teks.contains(rahasia), "salinan memuat {rahasia}");
    }
    // Owner tidak mendapat data penghuninya lewat jalan ini.
    let owner = k.u.get(&k.owner, "/akun/salinan").await.harus(200).isi;
    assert!(!owner.to_string().contains("Sari"));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penghuni_menghapus_akun_lalu_datanya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    siapkan_antrean(&k.u.pool).await.expect("antrean");
    let hapus = |sandi: &str| {
        let isi = json!({"kata_sandi": sandi, "kode": null});
        k.u.kirim(&k.penghuni, "POST", "/akun/hapus", isi)
    };
    hapus("bukan-kata-sandinya").await.harus(422);
    hapus(SANDI).await.harus(204);
    k.u.get(&k.penghuni, "/auth/saya").await.harus(401);
    k.u.masuk(HP, SANDI).await.harus(401);
    assert_eq!(k.cari("Sari Dewi").await, [""; 0]);
    assert_eq!(k.cari("81299998888").await, [""; 0]);

    // Owner dikabari, dan data yang ia simpan sendiri belum berubah.
    let kotak = format!("{}/notifikasi", k.pangkal);
    let kotak = k.u.get(&k.owner, &kotak).await.harus(200).isi;
    let kabar = &kotak["notifikasi"][0];
    assert_eq!(kabar["jenis"], "data_pribadi");
    assert_eq!(kabar["tujuan"], format!("/penghuni/{}", k.kontrak));
    let orang = k.rincian().await["data_penghuni"].clone();
    assert_eq!(orang["minta_hapus"], true);
    assert_eq!(orang["punya_akun"], false);
    assert_eq!(orang["nama"], "Sari");

    let path = format!("{}/penghuni/{}", k.pangkal, id(&orang["id"]));
    let hapus = || k.u.kirim(&k.owner, "DELETE", &path, Value::Null);
    hapus().await.harus(409);
    sqlx::query("UPDATE kontrak SET status = 'selesai', berakhir = '2026-03-01'")
        .execute(&k.u.pool)
        .await
        .expect("selesai");
    hapus().await.harus(204);
    hapus().await.harus(404);
    assert_eq!(k.cari("Sari").await, [""; 0]);
    assert_eq!(k.cari("81234567890").await, [""; 0]);
    let r = k.rincian().await;
    assert_eq!(r["nama"], "Penghuni dihapus");
    assert_eq!(r["data_penghuni"]["nomor_hp"], Value::Null);
    let isi = json!({"nama": "Sari", "nomor_hp": "0812 3456 7890", "wali": null});
    k.u.kirim(&k.owner, "PUT", &path, isi).await.harus(404);
    let undang = format!("{path}/undangan");
    let undang = k.u.kirim(&k.owner, "POST", &undang, Value::Null).await;
    undang.harus(404);

    // Uangnya tetap tercatat. Bukti transfernya hilang di jadwal harian.
    let jumlah: i64 = sqlx::query_scalar("SELECT jumlah FROM pembayaran")
        .fetch_one(&k.u.pool)
        .await
        .expect("pembayaran");
    assert_eq!(jumlah, 1_000_000);
    sqlx::query("UPDATE berkas SET dibuat_pada = now() - interval '2 days'")
        .execute(&k.u.pool)
        .await
        .expect("mundurkan");
    assert!(k.u.gudang.baca(&k.bukti).await.expect("baca").is_some());
    harian(&k.lingkungan()).await.expect("harian");
    assert!(k.u.gudang.baca(&k.bukti).await.expect("baca").is_none());
}

#[sqlx::test(migrator = "MIGRASI")]
async fn owner_terakhir_tidak_bisa_pergi_begitu_saja(pool: PgPool) {
    let u = Uji::baru(pool);
    let (satu, kos) = u.owner("a@kos.id", "Kos A").await;
    let hapus = |sesi: String| {
        let isi = json!({"kata_sandi": SANDI, "kode": null});
        let u = &u;
        async move { u.kirim(&sesi, "POST", "/akun/hapus", isi).await }
    };
    hapus(satu.clone()).await.harus(409);
    let token = u.undang(&satu, kos, "owner", &[]).await;
    let dua = u.terima(&token, "b@kos.id").await.harus(204);
    let dua = dua.cookie.expect("masuk");
    // Keduanya pergi pada saat yang sama: hanya satu yang berhasil.
    let (a, b) = tokio::join!(hapus(satu.clone()), hapus(dua.clone()));
    let mut kode = [a.kode.as_u16(), b.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 409]);

    // Yang tersisa bisa pergi setelah kosnya dijadwalkan tutup.
    let sisa = if a.kode == 409 { satu } else { dua };
    let path = format!("/organisasi/{kos}/penutupan");
    let isi = json!({"kata_sandi": SANDI});
    u.kirim(&sisa, "POST", &path, isi).await.harus(200);
    hapus(sisa).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kos_yang_ditutup_dihapus_setelah_tiga_puluh_hari(pool: PgPool) {
    let k = Kos::baru(pool).await;
    siapkan_antrean(&k.u.pool).await.expect("antrean");
    let (lain, kos_lain) = k.u.owner("b@kos.id", "Kos B").await;
    k.u.properti(&lain, kos_lain, "Mawar").await;
    let path = format!("{}/penutupan", k.pangkal);
    let tutup = |sandi: &str| {
        let isi = json!({"kata_sandi": sandi});
        k.u.kirim(&k.owner, "POST", &path, isi)
    };
    tutup("bukan-kata-sandinya").await.harus(422);
    let hari = (hari_ini() + 30.days()).to_string();
    assert_eq!(tutup(SANDI).await.harus(200).isi["hapus_pada"], hari);
    tutup(SANDI).await.harus(409);
    let saya = k.u.get(&k.penghuni, "/auth/saya").await.harus(200);
    assert_eq!(saya.isi["organisasi"][0]["hapus_pada"], hari);
    for _ in 0..2 {
        k.u.kirim(&k.owner, "DELETE", &path, Value::Null)
            .await
            .harus(204);
    }
    tutup(SANDI).await.harus(200);

    let mundur = |sisa: i32| {
        sqlx::query("UPDATE organisasi SET hapus_pada = (now() AT TIME ZONE 'Asia/Jakarta')::date + $2 WHERE id = $1")
            .bind(k.organisasi)
            .bind(sisa)
            .execute(&k.u.pool)
    };
    // Tiga hari sebelumnya diingatkan sekali, dan datanya masih utuh.
    mundur(1).await.expect("mundur");
    for _ in 0..2 {
        harian(&k.lingkungan()).await.expect("harian");
    }
    let kabar: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifikasi WHERE judul = 'Kos Anda segera dihapus'",
    )
    .fetch_one(&k.u.pool)
    .await
    .expect("kabar");
    assert_eq!(kabar, 1);
    k.rincian().await;

    mundur(0).await.expect("mundur");
    harian(&k.lingkungan()).await.expect("harian");
    k.u.get(&k.owner, &path.replace("penutupan", "properti"))
        .await
        .harus(404);
    let saya = k.u.get(&k.owner, "/auth/saya").await.harus(200);
    assert_eq!(saya.isi["organisasi"], json!([]));
    assert!(k.u.gudang.baca(&k.bukti).await.expect("baca").is_none());
    for tabel in penutupan::DIHAPUS {
        let sisa: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {tabel} WHERE organisasi_id = $1"
        )))
        .bind(k.organisasi)
        .fetch_one(&k.u.pool)
        .await
        .expect("sisa");
        assert_eq!(sisa, 0, "{tabel}");
    }
    // Kos lain tidak tersentuh, dan jadwal berikutnya tidak menemukan apa pun.
    let path = format!("/organisasi/{kos_lain}/properti");
    let isi = k.u.get(&lain, &path).await.harus(200).isi;
    assert_eq!(isi[0]["nama"], "Mawar");
    harian(&k.lingkungan()).await.expect("harian lagi");
}

/// Tabel baru yang lupa didaftarkan akan tertinggal saat kosnya dihapus, dan
/// urutan yang salah membuat penghapusannya gagal.
#[sqlx::test(migrator = "MIGRASI")]
async fn semua_tabel_kos_ikut_dihapus_berurutan(pool: PgPool) -> sqlx::Result<()> {
    let ada: HashSet<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND column_name = 'organisasi_id'",
    )
    .fetch_all(&pool)
    .await?
    .into_iter()
    .collect();
    let terdaftar = penutupan::DIHAPUS.iter().chain(penutupan::DISIMPAN);
    let terdaftar: HashSet<String> = terdaftar.map(|t| (*t).to_owned()).collect();
    assert_eq!(ada, terdaftar);

    let kunci: Vec<(String, String)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, confrelid::regclass::text FROM pg_constraint
         WHERE contype = 'f' AND conrelid <> confrelid",
    )
    .fetch_all(&pool)
    .await?;
    let urutan = |t: &str| penutupan::DIHAPUS.iter().position(|d| *d == t);
    for (dari, ke) in kunci {
        let Some(ditunjuk) = urutan(&ke) else {
            continue;
        };
        let penunjuk = urutan(&dari);
        assert!(
            penunjuk.is_some_and(|p| p < ditunjuk),
            "{dari} menunjuk {ke}, jadi harus dihapus lebih dulu"
        );
    }
    Ok(())
}
