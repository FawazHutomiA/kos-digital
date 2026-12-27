//! Kotak masuk, pengingat tagihan, pengumuman, serta push dan email.

mod bantu;

use bantu::{Uji, id};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::{MIGRASI, layanan};
use kos_kabar::KunciServer;
use kos_worker::{Lingkungan, ingatkan};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Kos {
    u: Uji,
    owner: String,
    penjaga: String,
    penghuni: String,
    organisasi: Uuid,
    properti: Uuid,
    kontrak: Uuid,
    pangkal: String,
}

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let properti = u.properti(&owner, organisasi, "Melati").await;
        let token = u.undang(&owner, organisasi, "penjaga", &[properti]).await;
        let penjaga = u.terima(&token, "081200000001").await.harus(204);
        let kontrak = u.kontrak(&owner, organisasi, properti).await;
        let token = u.undang_penghuni(&owner, organisasi, kontrak).await;
        let penghuni = u.terima(&token, "sari@uji.test").await.harus(204);
        u.kiriman();
        Self {
            owner,
            penjaga: penjaga.cookie.expect("masuk"),
            penghuni: penghuni.cookie.expect("masuk"),
            organisasi,
            properti,
            kontrak,
            pangkal: format!("/organisasi/{organisasi}"),
            u,
        }
    }

    async fn kirim(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> bantu::Jawaban {
        let path = format!("{}{path}", self.pangkal);
        self.u.kirim(sesi, metode, &path, isi).await
    }

    async fn kotak(&self, sesi: &str) -> Vec<Value> {
        let isi = self.kirim(sesi, "GET", "/notifikasi", Value::Null).await;
        let isi = isi.harus(200).isi;
        let daftar = isi["notifikasi"].as_array().expect("daftar").clone();
        let belum = daftar.iter().filter(|n| n["dibaca"] == false).count();
        assert_eq!(isi["belum_dibaca"], belum);
        daftar
    }

    async fn judul(&self, sesi: &str) -> Vec<String> {
        let kotak = self.kotak(sesi).await;
        let teks = |n: &Value| n["judul"].as_str().expect("judul").to_owned();
        kotak.iter().map(teks).collect()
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

    /// Jalankan jadwal pada jam sekian WIB di tanggal ini.
    async fn jadwal(&self, tanggal: Date, jam: i8) {
        let kini = Offset::constant(7)
            .to_timestamp(tanggal.at(jam, 10, 0, 0))
            .expect("waktu");
        ingatkan(&self.lingkungan(), kini).await.expect("jadwal");
    }

    /// Hanya satu tagihan yang belum dibayar, jatuh tempo pada tanggal ini.
    async fn satu_tagihan(&self, tempo: Date) {
        sqlx::query("DELETE FROM tagihan")
            .execute(&self.u.pool)
            .await
            .expect("kosong");
        sqlx::query(
            "INSERT INTO tagihan (organisasi_id, kontrak_id, jenis, dari, sampai, jumlah,
                                  tenggang_hari, denda_per_hari, denda_maks)
             VALUES ($1, $2, 'sewa', $3::text::date, $3::text::date + 30, 1000000, 3, 0, 0)",
        )
        .bind(self.organisasi)
        .bind(self.kontrak)
        .bind(tempo.to_string())
        .execute(&self.u.pool)
        .await
        .expect("tagihan");
    }

    async fn nyalakan(&self, sesi: &str, path: &str) -> bantu::Jawaban {
        let (_, kunci) = KunciServer::buat().expect("kunci");
        let isi = json!({
            "alamat": format!("{}{path}", self.u.asal_push),
            "p256dh": URL_SAFE_NO_PAD.encode(kunci),
            "auth": URL_SAFE_NO_PAD.encode([5; 16]),
        });
        self.u.kirim(sesi, "PUT", "/akun/push", isi).await
    }

    async fn umumkan(&self, sesi: &str, judul: &str) -> Uuid {
        let isi = json!({
            "kunci": Uuid::new_v4(), "properti": self.properti, "judul": judul, "isi": "Sampai sore.",
        });
        let jawaban = self.kirim(sesi, "POST", "/pengumuman", isi).await;
        id(&jawaban.harus(201).isi["id"])
    }
}

fn hari_ini() -> Date {
    Offset::constant(7).to_datetime(Timestamp::now()).date()
}

fn path(kiriman: &[(String, axum::body::Bytes)]) -> Vec<&str> {
    kiriman.iter().map(|(p, _)| p.as_str()).collect()
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pengingat_sesuai_jadwal_dan_tidak_ganda(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    let tempo = hari_ini();
    k.satu_tagihan(tempo).await;
    let geser = |n: i32| tempo.saturating_add(n.days());

    k.jadwal(geser(-10), 9).await;
    k.jadwal(geser(-7), 7).await;
    assert!(k.judul(&k.penghuni).await.is_empty(), "belum waktunya");

    // Dua pemanggilan sekaligus, lalu sekali lagi.
    tokio::join!(k.jadwal(geser(-7), 8), k.jadwal(geser(-7), 8));
    k.jadwal(geser(-7), 9).await;
    assert_eq!(
        k.judul(&k.penghuni).await,
        ["Tagihan kamar 101 jatuh tempo 7 hari lagi"]
    );
    assert_eq!(path(&k.u.kiriman()), ["/emails"], "salinannya juga sekali");

    // Tagihan yang disusun ulang dengan ID baru tidak mengulang pengingat.
    k.satu_tagihan(tempo).await;
    k.jadwal(geser(-6), 8).await;
    assert_eq!(k.judul(&k.penghuni).await.len(), 1);

    for n in -5..=6 {
        k.jadwal(geser(n), 8).await;
        k.jadwal(geser(n), 20).await;
        k.jadwal(geser(n), 21).await;
    }
    assert_eq!(
        k.judul(&k.penghuni).await,
        [
            "Tagihan kamar 101 sudah lewat jatuh tempo 3 hari",
            "Tagihan kamar 101 jatuh tempo hari ini",
            "Tagihan kamar 101 jatuh tempo besok",
            "Tagihan kamar 101 jatuh tempo 7 hari lagi",
        ]
    );
    let detak = layanan::detak_terakhir(&k.u.pool, layanan::PENGINGAT).await?;
    assert!(detak.is_some());
    assert!(k.judul(&k.owner).await.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pengingat_mengikuti_pengaturan_dan_pembayaran(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let tempo = hari_ini();
    k.satu_tagihan(tempo).await;
    let path = format!("/properti/{}/pengingat", k.properti);
    let atur = |hari: Value, jam: i16| {
        k.kirim(&k.owner, "PUT", &path, json!({ "hari": hari, "jam": jam }))
    };
    atur(json!([2]), 8).await.harus(422);
    atur(json!([1]), 5).await.harus(422);

    atur(json!([]), 8).await.harus(204);
    k.jadwal(tempo, 9).await;
    assert!(k.judul(&k.penghuni).await.is_empty(), "dimatikan");

    atur(json!([1, 0, 0]), 18).await.harus(204);
    let b = format!("/properti/{}", k.properti);
    let b = k.kirim(&k.owner, "GET", &b, Value::Null).await.harus(200);
    assert_eq!(b.isi["pengingat"], json!({"hari": [0, 1], "jam": 18}));
    k.jadwal(tempo, 17).await;
    assert!(k.judul(&k.penghuni).await.is_empty(), "belum jamnya");

    // Selama buktinya diperiksa, penghuni tidak ditagih.
    let kontrak = format!("/kontrak/{}", k.kontrak);
    let berkas = format!("{}{kontrak}/berkas", k.pangkal);
    let bukti = k.u.unggah(&k.penghuni, &berkas, bantu::PNG).await;
    let bayar = json!({
        "kunci": Uuid::new_v4(), "jumlah": 20_000_000, "tanggal": hari_ini().to_string(),
        "metode": "transfer", "berkas": bukti.harus(201).isi["id"],
    });
    let bayar = k
        .kirim(&k.penghuni, "POST", &format!("{kontrak}/pembayaran"), bayar)
        .await
        .harus(201);
    k.jadwal(tempo, 18).await;
    assert!(k.judul(&k.penghuni).await.is_empty(), "masih diperiksa");
    assert_eq!(
        k.judul(&k.owner).await,
        ["Pembayaran menunggu pengesahan: kamar 101 di Melati"]
    );
    assert!(k.judul(&k.penjaga).await.is_empty());

    let sahkan = format!("/pembayaran/{}/sahkan", id(&bayar.isi["id"]));
    k.kirim(&k.owner, "POST", &sahkan, Value::Null)
        .await
        .harus(204);
    assert_eq!(
        k.judul(&k.penghuni).await,
        ["Pembayaran disahkan: kamar 101 di Melati"]
    );
    k.jadwal(tempo, 19).await;
    assert_eq!(k.judul(&k.penghuni).await.len(), 1, "sudah lunas");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn keluhan_dikabarkan_dua_arah(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let isi = json!({
        "kunci": Uuid::new_v4(), "properti": k.properti, "kamar": null, "barang": null,
        "isi": "Lampu tangga mati", "foto": [],
    });
    let lapor = k.kirim(&k.penghuni, "POST", "/keluhan", isi).await;
    let keluhan = id(&lapor.harus(201).isi["id"]);
    for sesi in [&k.owner, &k.penjaga] {
        let kotak = k.kotak(sesi).await;
        assert_eq!(kotak.len(), 1);
        assert_eq!(kotak[0]["isi"], "Lampu tangga mati");
        assert_eq!(kotak[0]["tujuan"], format!("/keluhan/{keluhan}"));
    }
    assert!(k.judul(&k.penghuni).await.is_empty(), "pelakunya sendiri");

    let path = format!("/keluhan/{keluhan}/langkah");
    let langkah = |sesi: String, l: &'static str| {
        let isi = json!({"langkah": l, "catatan": "Uji"});
        let (k, path) = (&k, &path);
        async move { k.kirim(&sesi, "POST", path, isi).await.harus(204) }
    };
    langkah(k.penjaga.clone(), "kerjakan").await;
    langkah(k.penjaga.clone(), "selesaikan").await;
    let judul = k.judul(&k.penghuni).await;
    assert_eq!(judul.len(), 2);
    assert!(judul[0].starts_with("Sudah beres?"), "{judul:?}");
    assert!(judul[1].contains("sedang dikerjakan"), "{judul:?}");

    // Pelapor yang juga pengelola menerima satu kabar saja.
    let isi = json!({
        "kunci": Uuid::new_v4(), "properti": k.properti, "kamar": null, "barang": null,
        "isi": "Pagar macet", "foto": [],
    });
    let lapor = k.kirim(&k.penjaga, "POST", "/keluhan", isi).await;
    let path = format!("/keluhan/{}/langkah", id(&lapor.harus(201).isi["id"]));
    for (sesi, langkah) in [(&k.penjaga, "selesaikan"), (&k.owner, "buka_lagi")] {
        let isi = json!({"langkah": langkah, "catatan": "Uji"});
        k.kirim(sesi, "POST", &path, isi).await.harus(204);
    }
    let dibuka = k.judul(&k.penjaga).await;
    let dibuka = dibuka.iter().filter(|j| j.contains("dibuka lagi"));
    assert_eq!(dibuka.count(), 1);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penghuni_tidak_menerima_data_penghuni_lain(pool: PgPool) {
    let k = Kos::baru(pool).await;
    // Properti kedua di kos yang sama, dengan penghuni lain.
    let lain = k.u.properti(&k.owner, k.organisasi, "Kenanga").await;
    let budi =
        k.u.penghuni(&k.owner, k.organisasi, lain, "081200000009")
            .await;
    k.umumkan(&k.penjaga, "Air mati di Melati").await;
    let isi = json!({
        "kunci": Uuid::new_v4(), "properti": k.properti, "kamar": null, "barang": null,
        "isi": "Rahasia Sari", "foto": [],
    });
    let lapor = k.kirim(&k.penghuni, "POST", "/keluhan", isi).await;
    let keluhan = id(&lapor.harus(201).isi["id"]);
    k.satu_tagihan(hari_ini()).await;
    k.jadwal(hari_ini(), 9).await;

    assert!(k.kotak(&budi).await.is_empty());
    let milik = k.kotak(&k.penghuni).await;
    assert_eq!(milik.len(), 2);
    for path in [
        "/pengumuman",
        "/keluhan",
        "/kontrak",
        "/tagihan",
        "/properti",
        "/notifikasi",
    ] {
        let isi = k.kirim(&budi, "GET", path, Value::Null).await.harus(200);
        let isi = isi.isi.to_string();
        for bocor in [
            "Melati",
            "Rahasia Sari",
            &keluhan.to_string(),
            &k.kontrak.to_string(),
            &k.properti.to_string(),
        ] {
            assert!(!isi.contains(bocor), "{path} membocorkan {bocor}");
        }
    }
    // Orang lain yang menandai semuanya tidak menyentuh kabar milik Sari.
    let belum = |kotak: Vec<Value>| kotak.iter().filter(|n| n["dibaca"] == false).count();
    let semua = json!({"tujuan": null});
    k.kirim(&budi, "POST", "/notifikasi/dibaca", semua.clone())
        .await
        .harus(204);
    assert_eq!(belum(k.kotak(&k.penghuni).await), 2);
    let satu = json!({"tujuan": "/tagihan"});
    k.kirim(&k.penghuni, "POST", "/notifikasi/dibaca", satu)
        .await
        .harus(204);
    assert_eq!(belum(k.kotak(&k.penghuni).await), 1);
    k.kirim(&k.penghuni, "POST", "/notifikasi/dibaca", semua)
        .await
        .harus(204);
    assert_eq!(belum(k.kotak(&k.penghuni).await), 0);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pengumuman_sekali_dan_bisa_ditarik(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let kosong = json!({
        "kunci": Uuid::new_v4(), "properti": k.properti, "judul": "Air", "isi": "  ",
    });
    k.kirim(&k.owner, "POST", "/pengumuman", kosong)
        .await
        .harus(422);
    let isi = json!({
        "kunci": Uuid::new_v4(), "properti": k.properti, "judul": "Air mati", "isi": "Sampai sore.",
    });
    let kirim = || k.kirim(&k.owner, "POST", "/pengumuman", isi.clone());
    let (satu, dua) = tokio::join!(kirim(), kirim());
    let pengumuman = id(&satu.harus(201).isi["id"]);
    assert_eq!(pengumuman, id(&dua.harus(201).isi["id"]));
    k.kirim(&k.penjaga, "POST", "/pengumuman", isi.clone())
        .await
        .harus(409);
    assert_eq!(k.judul(&k.penghuni).await, ["Air mati"]);
    assert_eq!(path(&k.u.kiriman()), ["/emails"]);

    let daftar = |sesi: String| {
        let k = &k;
        async move {
            let d = k.kirim(&sesi, "GET", "/pengumuman", Value::Null).await;
            d.harus(200).isi
        }
    };
    let owner = daftar(k.owner.clone()).await;
    assert_eq!(owner[0]["penerima"], 1);
    assert_eq!(owner[0]["dibaca"], 0);
    let penghuni = daftar(k.penghuni.clone()).await;
    assert_eq!(penghuni[0]["penerima"], Value::Null);
    assert_eq!(penghuni[0]["bisa_ditarik"], false);

    let tarik = format!("/pengumuman/{pengumuman}/tarik");
    k.kirim(&k.penjaga, "POST", &tarik, Value::Null)
        .await
        .harus(403);
    k.kirim(&k.owner, "POST", &tarik, Value::Null)
        .await
        .harus(204);
    k.kirim(&k.owner, "POST", &tarik, Value::Null)
        .await
        .harus(404);
    assert!(k.judul(&k.penghuni).await.is_empty());
    assert_eq!(daftar(k.penghuni.clone()).await, json!([]));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn push_dulu_lalu_email(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    let pengaturan = || async {
        let p = k.u.get(&k.penghuni, "/akun/notifikasi").await;
        p.harus(200).isi
    };
    let awal = pengaturan().await;
    assert_eq!(awal["push"], Value::Null);
    assert_eq!(awal["kunci_push"], pengaturan().await["kunci_push"]);
    let kunci = awal["kunci_push"].as_str().expect("kunci");
    assert_eq!(URL_SAFE_NO_PAD.decode(kunci).expect("base64").len(), 65);

    // Alamat di luar layanan browser ditolak, begitu juga kunci yang rusak.
    for (alamat, p256dh) in [
        ("http://169.254.169.254/a".to_owned(), kunci),
        (format!("{}/p", k.u.asal_push), "AAAA"),
    ] {
        let isi =
            json!({"alamat": alamat, "p256dh": p256dh, "auth": URL_SAFE_NO_PAD.encode([5; 16])});
        k.u.kirim(&k.penghuni, "PUT", "/akun/push", isi)
            .await
            .harus(422);
    }
    k.u.kirim(&k.penghuni, "POST", "/akun/push/coba", Value::Null)
        .await
        .harus(409);

    k.nyalakan(&k.penghuni, "/sari").await.harus(204);
    assert_eq!(
        pengaturan().await["push"],
        format!("{}/sari", k.u.asal_push)
    );
    k.u.kirim(&k.penghuni, "POST", "/akun/push/coba", Value::Null)
        .await
        .harus(204);
    k.umumkan(&k.owner, "Satu").await;
    let kiriman = k.u.kiriman();
    assert_eq!(path(&kiriman), ["/sari", "/sari"], "tanpa email");
    assert!(!String::from_utf8_lossy(&kiriman[1].1).contains("Sampai sore"));

    // Browser yang sama dipakai akun lain: akun lama berhenti menerima di sana.
    k.nyalakan(&k.penjaga, "/sari").await.harus(204);
    assert_eq!(pengaturan().await["push"], Value::Null);
    k.umumkan(&k.owner, "Dua").await;
    let kiriman = k.u.kiriman();
    assert_eq!(path(&kiriman), ["/emails"]);
    let surat: Value = serde_json::from_slice(&kiriman[0].1).expect("json");
    assert_eq!(surat["to"][0], "sari@uji.test");
    let teks = surat["text"].as_str().expect("teks");
    assert!(teks.contains(&format!("/kos/{}/pengumuman", k.organisasi)));

    // Izin yang dicabut di perangkat dihapus, dan email menggantikannya.
    k.nyalakan(&k.penghuni, "/hilang").await.harus(204);
    k.umumkan(&k.owner, "Tiga").await;
    assert_eq!(path(&k.u.kiriman()), ["/hilang", "/emails"]);
    assert_eq!(pengaturan().await["push"], Value::Null);

    // Layanan push yang sibuk dicoba lagi oleh jadwal, bukan langsung diemailkan.
    k.nyalakan(&k.penghuni, "/penuh").await.harus(204);
    k.umumkan(&k.owner, "Empat").await;
    k.jadwal(hari_ini(), 5).await;
    assert_eq!(path(&k.u.kiriman()), ["/penuh"]);
    let lewat = "UPDATE notifikasi SET diambil_pada = now() - interval '6 minutes'";
    for harapan in [vec!["/penuh"], vec!["/penuh", "/emails"], vec![]] {
        sqlx::query(lewat).execute(&k.u.pool).await?;
        k.jadwal(hari_ini(), 5).await;
        assert_eq!(path(&k.u.kiriman()), harapan);
    }

    // Email bisa dimatikan, dan perangkat yang keluar tidak menerima apa pun.
    k.u.kirim(
        &k.penghuni,
        "PUT",
        "/akun/notifikasi",
        json!({"kabar_email": false}),
    )
    .await
    .harus(204);
    k.nyalakan(&k.penghuni, "/sari").await.harus(204);
    k.u.kirim(&k.penghuni, "POST", "/auth/keluar", Value::Null)
        .await
        .harus(204);
    k.umumkan(&k.owner, "Lima").await;
    assert!(k.u.kiriman().is_empty());
    Ok(())
}
