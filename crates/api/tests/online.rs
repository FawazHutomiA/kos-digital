//! Pembayaran online: uang yang masuk, kabar yang tidak bisa dipercaya, selisih
//! dengan Midtrans, dan pengembalian.

mod bantu;

use bantu::{
    Jawaban, Uji, id,
    midtrans::{KUNCI, KUNCI_UJI, MidtransTiruan, kabar},
};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::MIGRASI;
use kos_worker::{Lingkungan, cocokkan, ingatkan};
use serde_json::{Value, json};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

fn hari_ini() -> Date {
    Offset::constant(7).to_datetime(Timestamp::now()).date()
}

/// Kos dengan akun Midtrans sungguhan dan satu penghuni yang masuk hari ini.
struct Kos {
    u: Uji,
    m: MidtransTiruan,
    owner: String,
    penghuni: String,
    organisasi: Uuid,
    kontrak: Uuid,
}

const SEWA: i64 = 1_000_000;

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let mut u = Uji::baru(pool);
        let m = MidtransTiruan::pasang(&mut u);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let properti = u.properti(&owner, organisasi, "Melati").await;
        let path = format!("/organisasi/{organisasi}/properti/{properti}");
        let b = u.get(&owner, &path).await.harus(200);
        let isi = bantu::kontrak(id(&b.isi["kamar"][0]["id"]), &hari_ini().to_string());
        let path = format!("/organisasi/{organisasi}/kontrak");
        let kontrak = id(&u.kirim(&owner, "POST", &path, isi).await.harus(201).isi["id"]);
        let token = u.undang_penghuni(&owner, organisasi, kontrak).await;
        let masuk = u.terima(&token, "081200000002").await.harus(204);
        let k = Self {
            u,
            m,
            owner,
            penghuni: masuk.cookie.expect("masuk"),
            organisasi,
            kontrak,
        };
        k.u.dua_langkah(&k.owner).await;
        k.sambungkan(KUNCI).await.harus(204);
        k.kabar_baru(&k.owner).await;
        k.m.terima();
        k
    }

    async fn dari(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> Jawaban {
        let path = format!("/organisasi/{}{path}", self.organisasi);
        self.u.kirim(sesi, metode, &path, isi).await
    }

    async fn sambungkan(&self, kunci: &str) -> Jawaban {
        let isi = json!({ "kunci": kunci });
        self.dari(&self.owner, "PUT", "/pembayaran-online", isi)
            .await
    }

    async fn pengaturan(&self) -> Value {
        self.dari(&self.owner, "GET", "/pembayaran-online", Value::Null)
            .await
            .harus(200)
            .isi
    }

    async fn buku(&self, sesi: &str) -> Value {
        let path = format!("/kontrak/{}/tagihan", self.kontrak);
        self.dari(sesi, "GET", &path, Value::Null)
            .await
            .harus(200)
            .isi
    }

    async fn minta(&self, jumlah: i64) -> Jawaban {
        let path = format!("/kontrak/{}/bayar-online", self.kontrak);
        self.dari(&self.penghuni, "POST", &path, json!({ "jumlah": jumlah }))
            .await
    }

    /// Halaman bayar yang baru dibuat penghuni.
    async fn halaman(&self, jumlah: i64) -> Uuid {
        id(&self.minta(jumlah).await.harus(201).isi["id"])
    }

    /// Halaman yang sudah dibayar dan sudah tercatat. Hasilnya transaksi dan pembayarannya.
    async fn lunas(&self, jumlah: i64, cara: &str) -> (Uuid, Uuid) {
        let t = self.halaman(jumlah).await;
        self.m.atur(t, "settlement", jumlah, cara);
        self.u
            .kabar_midtrans(kabar(t, "settlement", jumlah, KUNCI))
            .await
            .harus(200);
        let p: Uuid =
            sqlx::query_scalar("SELECT pembayaran_id FROM transaksi_online WHERE id = $1")
                .bind(t)
                .fetch_one(&self.u.pool)
                .await
                .expect("pembayaran");
        (t, p)
    }

    async fn periksa(&self, sesi: &str, t: Uuid) -> Jawaban {
        sqlx::query("UPDATE transaksi_online SET diperiksa_pada = NULL")
            .execute(&self.u.pool)
            .await
            .expect("waktu");
        let path = format!("/transaksi-online/{t}/periksa");
        self.dari(sesi, "POST", &path, Value::Null).await
    }

    async fn status(&self, t: Uuid) -> String {
        sqlx::query_scalar("SELECT status FROM transaksi_online WHERE id = $1")
            .bind(t)
            .fetch_one(&self.u.pool)
            .await
            .expect("status")
    }

    async fn harian(&self) -> anyhow::Result<()> {
        let m = self.u.midtrans.as_ref().expect("midtrans");
        cocokkan(&self.u.pool, m, self.organisasi).await
    }

    async fn kembalikan(&self, p: Uuid, isi: Value) -> Jawaban {
        self.dari(
            &self.owner,
            "POST",
            &format!("/pembayaran/{p}/kembalikan"),
            isi,
        )
        .await
    }

    /// Judul kabar yang belum pernah dibaca oleh uji ini.
    async fn kabar_baru(&self, sesi: &str) -> Vec<String> {
        let isi = self
            .dari(sesi, "GET", "/notifikasi", Value::Null)
            .await
            .harus(200)
            .isi;
        let judul = isi["notifikasi"]
            .as_array()
            .unwrap_or_else(|| panic!("daftar kabar: {isi}"))
            .iter()
            .map(|n| n["judul"].as_str().expect("judul").to_owned())
            .collect();
        sqlx::query("DELETE FROM notifikasi")
            .execute(&self.u.pool)
            .await
            .expect("bersihkan");
        judul
    }

    async fn jumlah_pembayaran(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM pembayaran")
            .fetch_one(&self.u.pool)
            .await
            .expect("jumlah")
    }
}

fn kembali(jumlah: i64, lewat: &str) -> Value {
    json!({
        "kunci": Uuid::new_v4(), "jumlah": jumlah, "tanggal": hari_ini().to_string(), "lewat": lewat,
        "alasan": "Kelebihan bayar",
    })
}

#[sqlx::test(migrator = "MIGRASI")]
async fn uang_yang_masuk_melunasi_tagihannya_sendiri(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let b = k.buku(&k.penghuni).await;
    assert_eq!(b["online_minimal"], 10_000);
    // Hanya penghuni yang ditawari, karena hanya ia yang membayar.
    assert_eq!(k.buku(&k.owner).await["online_minimal"], Value::Null);

    let t = k.halaman(SEWA).await;
    let (path, pesanan, header) = k.m.terima().pop().expect("pesanan");
    assert_eq!(path, "/app/snap/v1/transactions");
    assert_eq!(pesanan["transaction_details"]["order_id"], json!(t));
    assert_eq!(pesanan["transaction_details"]["gross_amount"], SEWA);
    // Midtrans tidak menerima data pribadi penghuni.
    let teks = pesanan.to_string();
    assert!(!teks.contains("Sari") && !teks.contains("812"), "{teks}");
    let kabar_ke = &header["x-override-notification"];
    assert_eq!(kabar_ke, "https://kos.test/api/v1/midtrans/kabar");
    let b = k.buku(&k.penghuni).await;
    assert_eq!(b["online_menunggu"][0]["id"], json!(t));
    assert_eq!(b["sisa"], SEWA, "belum dibayar");

    k.m.atur(t, "settlement", SEWA, "qris");
    k.u.kabar_midtrans(kabar(t, "settlement", SEWA, KUNCI))
        .await
        .harus(200);
    let b = k.buku(&k.owner).await;
    assert_eq!(b["status"], "lunas");
    let p = &b["pembayaran"][0];
    assert_eq!(
        (&p["metode"], &p["status"], &p["cara"], &p["kuitansi"]),
        (
            &json!("online"),
            &json!("sah"),
            &json!("QRIS"),
            &json!("KW-00001")
        )
    );
    assert_eq!(p["tanggal"], hari_ini().to_string());
    assert_eq!(k.buku(&k.penghuni).await["online_menunggu"], json!([]));
    let kuitansi = format!(
        "/organisasi/{}/pembayaran/{}/kuitansi",
        k.organisasi,
        id(&p["id"])
    );
    assert_eq!(k.u.unduh(&k.penghuni, &kuitansi).await.0, 200);

    // Owner dan penghuni sama-sama dikabari, lalu riwayatnya atas nama pembayar.
    let judul: Vec<String> = sqlx::query_scalar("SELECT judul FROM notifikasi ORDER BY judul")
        .fetch_all(&k.u.pool)
        .await
        .expect("kabar");
    assert!(
        judul.contains(&"Pembayaran diterima: kamar 101".to_owned()),
        "{judul:?}"
    );
    assert!(
        judul.contains(&"Pembayaran online masuk: kamar 101".to_owned()),
        "{judul:?}"
    );
    let laporan = k
        .dari(&k.owner, "GET", "/laporan", Value::Null)
        .await
        .harus(200)
        .isi
        .to_string();
    assert!(laporan.contains("\"online\":1000000"), "{laporan}");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kabar_palsu_ganda_dan_terbalik_tidak_merusak_catatan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let t = k.halaman(SEWA).await;

    // Palsu: tanda tangan salah, kunci orang lain, isi diubah, dan pesanan yang tidak ada.
    let mut diubah = kabar(t, "settlement", SEWA, KUNCI);
    diubah["gross_amount"] = json!("1.00");
    let mut tanpa_tanda = kabar(t, "settlement", SEWA, KUNCI);
    tanpa_tanda["signature_key"] = Value::Null;
    for palsu in [
        kabar(t, "settlement", SEWA, "tebakan"),
        kabar(t, "settlement", SEWA, KUNCI_UJI),
        diubah,
        tanpa_tanda,
        kabar(Uuid::new_v4(), "settlement", SEWA, KUNCI),
        json!({}),
    ] {
        k.u.kabar_midtrans(palsu).await.harus(404);
    }
    // Tanda tangannya benar, tetapi Midtrans sendiri berkata belum dibayar.
    k.m.atur(t, "pending", SEWA, "bank_transfer");
    let sah = kabar(t, "settlement", SEWA, KUNCI);
    k.u.kabar_midtrans(sah.clone()).await.harus(200);
    k.m.ubah(t, |p| {
        p["transaction_status"] = json!("settlement");
        p["fraud_status"] = json!("challenge");
    });
    k.u.kabar_midtrans(sah.clone()).await.harus(200);
    assert_eq!(
        (k.jumlah_pembayaran().await, k.status(t).await.as_str()),
        (0, "menunggu")
    );

    // Ganda, juga bila datang bersamaan dengan penghuni yang kembali dari halaman bayar.
    k.m.atur(t, "settlement", SEWA, "bank_transfer");
    let (a, b, c) = tokio::join!(
        k.u.kabar_midtrans(sah.clone()),
        k.u.kabar_midtrans(sah.clone()),
        k.periksa(&k.penghuni, t),
    );
    a.harus(200);
    b.harus(200);
    assert_eq!(c.harus(200).isi["status"], "lunas");
    k.u.kabar_midtrans(sah).await.harus(200);
    assert_eq!(k.jumlah_pembayaran().await, 1);

    // Terbalik: kabar lama tentang "pending" dan "expire" datang setelah lunas.
    for lama in ["pending", "expire", "cancel"] {
        k.u.kabar_midtrans(kabar(t, lama, SEWA, KUNCI))
            .await
            .harus(200);
    }
    let b = k.buku(&k.owner).await;
    assert_eq!((&b["status"], &b["saldo"]), (&json!("lunas"), &json!(0)));
    assert_eq!(k.pengaturan().await["selisih"], json!([]));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn uang_yang_masuk_setelah_halamannya_berakhir_tetap_tercatat(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let t = k.halaman(SEWA).await;
    k.m.atur(t, "expire", SEWA, "qris");
    let j = k.periksa(&k.penghuni, t).await.harus(200);
    assert_eq!(j.isi["status"], "kedaluwarsa");
    k.m.atur(t, "settlement", SEWA, "qris");
    k.u.kabar_midtrans(kabar(t, "settlement", SEWA, KUNCI))
        .await
        .harus(200);
    assert_eq!(
        (k.status(t).await.as_str(), k.jumlah_pembayaran().await),
        ("lunas", 1)
    );
}

#[sqlx::test(migrator = "MIGRASI")]
async fn gangguan_midtrans_tidak_menghilangkan_uang(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let t = k.halaman(SEWA).await;
    k.m.atur(t, "settlement", SEWA, "qris");
    k.m.mati(Some(503));
    // Dijawab gagal, supaya Midtrans mengirim kabarnya lagi.
    let sah = kabar(t, "settlement", SEWA, KUNCI);
    k.u.kabar_midtrans(sah).await.harus(503);
    k.periksa(&k.penghuni, t).await.harus(503);
    assert!(k.harian().await.is_err(), "jadwal harian harus gagal");
    k.minta(500_000).await.harus(503);
    assert_eq!(k.jumlah_pembayaran().await, 0);

    // Kabarnya tidak pernah sampai lagi. Jadwal setiap jam yang menemukannya.
    k.m.mati(None);
    sqlx::query("UPDATE transaksi_online SET dibuat_pada = now() - interval '1 hour'")
        .execute(&k.u.pool)
        .await
        .expect("waktu");
    let l = Lingkungan {
        pool: k.u.pool.clone(),
        gudang: k.u.gudang.clone(),
        pengirim: k.u.pengirim.clone(),
        midtrans: k.u.midtrans.clone(),
        database: None,
    };
    ingatkan(&l, Timestamp::now()).await.expect("jadwal");
    assert_eq!(
        (k.status(t).await.as_str(), k.jumlah_pembayaran().await),
        ("lunas", 1)
    );
}

#[sqlx::test(migrator = "MIGRASI")]
async fn selisih_dengan_midtrans_ditemukan_jadwal_harian(pool: PgPool) {
    let k = Kos::baru(pool).await;
    // Jumlahnya bukan yang diminta, jadi tidak dicatat sendiri.
    let beda = k.halaman(400_000).await;
    k.m.atur(beda, "settlement", 40_000, "qris");
    // Lunas di sini, tetapi dibatalkan di Midtrans.
    let (hilang, _) = k.lunas(300_000, "qris").await;
    k.m.ubah(hilang, |p| p["transaction_status"] = json!("cancel"));
    // Dikembalikan dari dasbor Midtrans tanpa sepengetahuan kita.
    let (dasbor, bayar_dasbor) = k.lunas(200_000, "qris").await;
    k.m.kembalikan(dasbor, 50_000);
    k.kabar_baru(&k.owner).await;

    k.harian().await.expect("dicocokkan");
    let p = k.pengaturan().await;
    let mut jenis: Vec<(Uuid, String, Value)> = p["selisih"]
        .as_array()
        .expect("daftar")
        .iter()
        .map(|s| {
            let jenis = s["jenis"].as_str().expect("jenis").to_owned();
            (id(&s["id"]), jenis, s["jumlah_midtrans"].clone())
        })
        .collect();
    jenis.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(
        jenis,
        [
            (beda, "jumlah_beda".to_owned(), json!(40_000)),
            (hilang, "tidak_ada".to_owned(), Value::Null),
        ]
    );
    let judul = k.kabar_baru(&k.owner).await;
    assert_eq!(judul, ["Pembayaran online perlu diperiksa"; 2]);

    // Pengembalian dari dasbor dicatat sendiri dan membuka lagi tagihannya.
    let b = k.buku(&k.owner).await;
    let p = b["pembayaran"]
        .as_array()
        .and_then(|s| s.iter().find(|p| p["id"] == json!(bayar_dasbor)))
        .expect("pembayaran");
    assert_eq!(p["pengembalian"][0]["jumlah"], 50_000);
    assert_eq!(b["sisa"], SEWA - 300_000 - 150_000);

    // Dicocokkan lagi: tidak ada kabar maupun catatan ganda. Yang sudah dibereskan
    // owner tidak muncul lagi, dan yang ternyata benar hilang sendiri.
    let path = format!("/transaksi-online/{beda}/beres");
    k.dari(&k.owner, "POST", &path, Value::Null)
        .await
        .harus(204);
    k.m.ubah(hilang, |p| p["transaction_status"] = json!("settlement"));
    k.harian().await.expect("dicocokkan lagi");
    assert_eq!(k.pengaturan().await["selisih"], json!([]));
    assert_eq!(k.kabar_baru(&k.owner).await, Vec::<String>::new());
    assert_eq!(k.buku(&k.owner).await["sisa"], SEWA - 300_000 - 150_000);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pengembalian_tidak_pernah_dobel(opsi: PgPoolOptions, sambung: PgConnectOptions) {
    // Satu koneksi saja, supaya permintaan yang memegang dua sekaligus ketahuan.
    let opsi = opsi
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5));
    let pool = opsi.connect_with(sambung).await.expect("pool");
    let k = Kos::baru(pool).await;
    let (t, p) = k.lunas(SEWA, "qris").await;
    // Uang yang sudah masuk tidak bisa dianggap tidak pernah ada.
    let path = format!("/pembayaran/{p}/batalkan");
    k.dari(&k.owner, "POST", &path, json!({"alasan": "Salah"}))
        .await
        .harus(409);

    k.kabar_baru(&k.penghuni).await;
    let isi = kembali(300_000, "midtrans");
    let (a, b) = tokio::join!(k.kembalikan(p, isi.clone()), k.kembalikan(p, isi.clone()));
    assert_eq!(
        a.harus(201).isi,
        b.harus(201).isi,
        "tombol tertekan dua kali"
    );
    k.harian().await.expect("dicocokkan");
    let b = k.buku(&k.owner).await;
    assert_eq!(b["sisa"], 300_000);
    let r = &b["pembayaran"][0]["pengembalian"];
    assert_eq!(r.as_array().map(Vec::len), Some(1));
    assert_eq!(
        (&r[0]["status"], &r[0]["midtrans"]),
        (&json!("selesai"), &json!(true))
    );
    assert_eq!(
        k.kabar_baru(&k.penghuni).await,
        ["Uang dikembalikan: kamar 101 di Melati"]
    );

    // Tidak bisa melebihi yang tersisa.
    let j = k.kembalikan(p, kembali(700_001, "manual")).await.harus(422);
    assert_eq!(j.isi["kolom"], "jumlah");

    // Ditolak Midtrans: catatannya kembali seperti semula.
    k.m.tolak_kembali(412);
    k.kembalikan(p, kembali(700_000, "midtrans"))
        .await
        .harus(409);
    assert_eq!(k.buku(&k.owner).await["sisa"], 300_000);

    // Terputus: uangnya tetap dipesan, supaya tidak dikembalikan dua kali, lalu
    // dianggap gagal bila sehari kemudian tidak ada di Midtrans.
    k.m.tolak_kembali(502);
    k.kembalikan(p, kembali(700_000, "midtrans"))
        .await
        .harus(201);
    assert_eq!(k.buku(&k.owner).await["sisa"], SEWA);
    k.kembalikan(p, kembali(1, "manual")).await.harus(422);
    k.harian().await.expect("masih diproses");
    assert_eq!(k.buku(&k.owner).await["sisa"], SEWA);
    sqlx::query("UPDATE pengembalian SET dibuat_pada = now() - interval '25 hours' WHERE status = 'diproses'")
        .execute(&k.u.pool)
        .await
        .expect("waktu");
    k.harian().await.expect("dianggap gagal");
    assert_eq!(k.buku(&k.owner).await["sisa"], 300_000);

    // Owner mentransfer sendiri. Laporannya berkurang pada hari uangnya kembali.
    k.kembalikan(p, kembali(700_000, "manual")).await.harus(201);
    assert_eq!(k.buku(&k.owner).await["sisa"], SEWA);
    let laporan = k.dari(&k.owner, "GET", "/laporan", Value::Null).await;
    let laporan = laporan.harus(200).isi.to_string();
    assert!(laporan.contains("\"pemasukan\":0"), "{laporan}");
    assert_eq!(k.status(t).await, "lunas");
    assert_eq!(k.pengaturan().await["selisih"], json!([]));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pengembalian_diperiksa_sesuai_cara_bayarnya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    // Midtrans tidak bisa mengembalikan virtual account.
    let (_, va) = k.lunas(300_000, "bank_transfer").await;
    let j = k.kembalikan(va, kembali(1000, "midtrans")).await.harus(422);
    assert_eq!(j.isi["kolom"], "lewat");
    k.kembalikan(va, kembali(1000, "manual")).await.harus(201);

    // Pembayaran tunai yang kelebihan juga bisa dikembalikan, lalu tidak bisa dibatalkan.
    let path = format!("/kontrak/{}/pembayaran", k.kontrak);
    let isi = json!({
        "kunci": Uuid::new_v4(), "jumlah": 5_000_000, "tanggal": hari_ini().to_string(),
        "metode": "tunai", "berkas": null,
    });
    let tunai = id(&k.dari(&k.owner, "POST", &path, isi).await.harus(201).isi["id"]);
    k.kembalikan(tunai, kembali(4_000_000, "manual"))
        .await
        .harus(201);
    let path = format!("/pembayaran/{tunai}/batalkan");
    k.dari(&k.owner, "POST", &path, json!({"alasan": "Salah"}))
        .await
        .harus(409);
    let mut lampau = kembali(1, "manual");
    lampau["tanggal"] = json!(hari_ini().saturating_sub(1.day()).to_string());
    let j = k.kembalikan(tunai, lampau).await.harus(422);
    assert_eq!(j.isi["kolom"], "tanggal");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn halaman_bayar_dibuat_seperlunya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    for (jumlah, kode) in [(0, 422), (-5, 422), (9_999, 422), (SEWA + 1, 422)] {
        let j = k.minta(jumlah).await.harus(kode);
        assert_eq!(j.isi["kolom"], "jumlah");
    }
    // Jumlah yang sama memakai halaman yang sama. Jumlah lain menutup yang lama.
    let a = k.halaman(SEWA).await;
    assert_eq!(k.halaman(SEWA).await, a);
    k.m.atur(a, "pending", SEWA, "bank_transfer");
    let b = k.halaman(500_000).await;
    assert_ne!(a, b);
    assert_eq!(
        k.periksa(&k.penghuni, a).await.harus(200).isi["status"],
        "batal"
    );
    // Tidak bisa dipakai membanjiri akun Midtrans owner.
    for i in 0..8 {
        k.halaman(20_000 + i).await;
    }
    k.minta(30_000).await.harus(409);

    // Akun Midtrans yang belum aktif dikabarkan kepada owner, sekali sehari.
    sqlx::query("UPDATE transaksi_online SET dibuat_pada = now() - interval '2 days'")
        .execute(&k.u.pool)
        .await
        .expect("waktu");
    k.kabar_baru(&k.owner).await;
    k.m.belum_aktif();
    k.minta(30_000).await.harus(409);
    assert_eq!(
        k.kabar_baru(&k.owner).await,
        ["Midtrans menolak pembayaran"]
    );

    // Halaman yang tidak pernah dibayar berakhir sendiri.
    k.m.hapus(b);
    sqlx::query("UPDATE transaksi_online SET kedaluwarsa = now() - interval '2 hours'")
        .execute(&k.u.pool)
        .await
        .expect("waktu");
    k.harian().await.expect("dicocokkan");
    assert_eq!(k.status(b).await, "kedaluwarsa");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn akun_percobaan_tidak_pernah_masuk_pembukuan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    k.sambungkan(KUNCI_UJI).await.harus(204);
    let p = k.pengaturan().await;
    assert_eq!(
        (&p["akun"]["uji"], &p["akun"]["akhiran"]),
        (&json!(true), &json!("5678"))
    );
    assert_eq!(k.buku(&k.penghuni).await["online_minimal"], Value::Null);
    k.minta(SEWA).await.harus(409);

    k.m.terima();
    let path = "/pembayaran-online/coba";
    let t = id(&k
        .dari(&k.owner, "POST", path, Value::Null)
        .await
        .harus(201)
        .isi["id"]);
    let (alamat, ..) = k.m.terima().pop().expect("pesanan");
    assert_eq!(alamat, "/sandbox.app/snap/v1/transactions");
    k.m.atur(t, "settlement", 10_000, "qris");
    k.u.kabar_midtrans(kabar(t, "settlement", 10_000, KUNCI_UJI))
        .await
        .harus(200);
    let p = k.pengaturan().await;
    assert_eq!(p["percobaan"]["status"], "lunas");
    assert_eq!(k.jumlah_pembayaran().await, 0);
    assert_eq!(k.buku(&k.owner).await["sisa"], SEWA);
    k.periksa(&k.penghuni, t).await.harus(404);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kunci_midtrans_terlindungi(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    // Sesi tanpa verifikasi dua langkah tidak bisa membelokkan uang.
    sqlx::query("UPDATE sesi SET dua_langkah = false")
        .execute(&k.u.pool)
        .await?;
    let j = k.sambungkan(KUNCI_UJI).await.harus(403);
    assert_eq!(j.isi["kode"], "perlu_dua_langkah");
    let (_, p) = k.lunas(100_000, "qris").await;
    k.kembalikan(p, kembali(1000, "midtrans")).await.harus(403);
    k.kembalikan(p, kembali(1000, "manual")).await.harus(201);
    sqlx::query("UPDATE sesi SET dua_langkah = true")
        .execute(&k.u.pool)
        .await?;

    for salah in [
        "",
        "pendek",
        "Mid-client-abcdefgh-1234",
        "Mid-server-tidak-dikenal",
        "Mid server dengan spasi",
    ] {
        let j = k.sambungkan(salah).await.harus(422);
        assert_eq!(j.isi["kolom"], "kunci", "{salah}");
    }
    // Kuncinya tidak tersimpan apa adanya dan tidak pernah dikirim balik.
    let isi: Vec<u8> = sqlx::query_scalar("SELECT kunci FROM akun_midtrans")
        .fetch_one(&k.u.pool)
        .await?;
    assert!(!isi.windows(10).any(|w| w == b"Mid-server"));
    assert!(!k.pengaturan().await.to_string().contains("Mid-server"));

    // Semua owner dikabari, termasuk yang mengubahnya.
    k.kabar_baru(&k.owner).await;
    k.dari(&k.owner, "DELETE", "/pembayaran-online", Value::Null)
        .await
        .harus(204);
    assert_eq!(k.kabar_baru(&k.owner).await, ["Akun Midtrans dilepas"]);
    k.minta(100_000).await.harus(409);
    // Tidak ada pembayaran yang berjalan, jadi kuncinya langsung dibuang.
    let tersisa: i64 =
        sqlx::query_scalar("SELECT count(*) FROM akun_midtrans WHERE kunci IS NOT NULL")
            .fetch_one(&k.u.pool)
            .await?;
    assert_eq!(tersisa, 0);
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kunci_yang_diganti_atau_dilepas_tidak_menghilangkan_uang(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let t = k.halaman(400_000).await;
    // Server key diganti di dasbor Midtrans. Owner dikabari sekali, dan penghuni
    // tidak ditawari lagi.
    k.m.cabut(KUNCI);
    k.periksa(&k.penghuni, t).await.harus(409);
    k.harian().await.expect("bukan kegagalan jadwal");
    assert_eq!(k.kabar_baru(&k.owner).await, ["Pembayaran online berhenti"]);
    assert_eq!(k.pengaturan().await["akun"]["ditolak"], true);
    assert_eq!(k.buku(&k.penghuni).await["online_minimal"], Value::Null);

    // Kunci baru dari akun yang sama menemukan uang yang masuk sementara itu.
    let baru = format!("{KUNCI}-ganti");
    k.sambungkan(&baru).await.harus(204);
    k.m.atur(t, "settlement", 400_000, "qris");
    k.u.kabar_midtrans(kabar(t, "settlement", 400_000, &baru))
        .await
        .harus(200);
    assert_eq!(k.status(t).await, "lunas");

    // Akunnya dilepas selagi halaman bayarnya masih terbuka.
    let t = k.halaman(100_000).await;
    k.dari(&k.owner, "DELETE", "/pembayaran-online", Value::Null)
        .await
        .harus(204);
    k.m.atur(t, "settlement", 100_000, "qris");
    k.u.kabar_midtrans(kabar(t, "settlement", 100_000, &baru))
        .await
        .harus(200);
    assert_eq!(
        (k.status(t).await.as_str(), k.jumlah_pembayaran().await),
        ("lunas", 2)
    );
}

#[sqlx::test(migrator = "MIGRASI")]
async fn tanpa_kunci_enkripsi_fiturnya_mati(pool: PgPool) {
    let mut k = Kos::baru(pool).await;
    k.u.midtrans = None;
    k.u.ganti_ai(None);
    assert_eq!(k.pengaturan().await["tersedia"], false);
    assert_eq!(k.buku(&k.penghuni).await["online_minimal"], Value::Null);
    k.minta(SEWA).await.harus(409);
    k.sambungkan(KUNCI).await.harus(409);
    k.u.kabar_midtrans(json!({})).await.harus(404);
}
