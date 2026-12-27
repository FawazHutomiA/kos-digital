//! Paket, tagihan langganan, admin platform, akses bantuan, dan ekspor.
//!
//! Penguncian setiap rute diuji di `hak_akses.rs`.

mod bantu;

use std::io::{Cursor, Read};

use bantu::{Uji, kontrak, panduan};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{MIGRASI, langganan};
use kos_domain::{akun::Identitas, kos::Zona};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn hari_ini() -> Date {
    Zona::Wib.tanggal(Timestamp::now())
}

async fn pakai(u: &Uji, organisasi: Uuid, paket: &str, sisa_hari: Option<i32>) {
    sqlx::query(
        "UPDATE langganan SET paket = $2::text::paket, coba = false,
                sampai = (now() AT TIME ZONE 'Asia/Jakarta')::date + $3 WHERE organisasi_id = $1",
    )
    .bind(organisasi)
    .bind(paket)
    .bind(sisa_hari)
    .execute(&u.pool)
    .await
    .expect("paket");
}

async fn admin(u: &Uji) -> String {
    let (sesi, _) = u.owner("admin@kos.id", "Kos Admin").await;
    let akun = Identitas::Email("admin@kos.id".into());
    let ada = langganan::atur_admin(&u.pool, &akun, true).await;
    assert!(ada.expect("admin"));
    // Kata sandi saja tidak cukup untuk seorang admin.
    let tolak = u.get(&sesi, "/admin").await.harus(403);
    assert_eq!(tolak.isi["kode"], "perlu_dua_langkah");
    u.dua_langkah(&sesi).await;
    let isi = json!({"cara_bayar": "Transfer ke rekening uji"});
    u.kirim(&sesi, "PUT", "/admin/pengaturan", isi)
        .await
        .harus(204);
    sesi
}

fn beli(paket: &str, bulan: i32) -> Value {
    json!({"paket": paket, "bulan": bulan})
}

#[sqlx::test(migrator = "MIGRASI")]
async fn batas_paket_ditegakkan_server(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let pangkal = format!("/organisasi/{kos}");
    let di = |akhir: &str| format!("{pangkal}{akhir}");
    let ditolak = |j: bantu::Jawaban| assert_eq!(j.harus(409).isi["kode"], "batas_paket");

    // Undangan dari masa coba yang belum dipakai saat pindah ke Gratis.
    let telanjur = u.undang(&owner, kos, "penjaga", &[]).await;
    pakai(&u, kos, "gratis", None).await;
    ditolak(u.terima(&telanjur, "081200000001").await);

    let isi = panduan("Terlalu besar", 2, 3);
    ditolak(u.kirim(&owner, "POST", &di("/properti"), isi).await);
    let isi = panduan("Melati", 1, 4);
    let melati = u.kirim(&owner, "POST", &di("/properti"), isi).await;
    let melati = bantu::id(&melati.harus(201).isi["id"]);
    let bangunan = u.get(&owner, &di(&format!("/properti/{melati}"))).await;
    let tipe = bangunan.harus(200).isi["tipe"][0]["id"].clone();
    let tambah = di(&format!("/properti/{melati}/kamar"));
    let isi = |nomor: &[&str]| json!({"tipe": tipe, "lantai": 1, "daftar_nomor": nomor});
    ditolak(u.kirim(&owner, "POST", &tambah, isi(&["A", "B"])).await);

    // Dua permintaan bersamaan untuk satu tempat yang tersisa.
    let (satu, dua) = (isi(&["A"]), isi(&["B"]));
    let (satu, dua) = tokio::join!(
        u.kirim(&owner, "POST", &tambah, satu),
        u.kirim(&owner, "POST", &tambah, dua),
    );
    let mut kode = [satu.kode.as_u16(), dua.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 409]);

    // Impor juga menghitung kamarnya, dan kamar arsip tidak bisa dipulihkan diam-diam.
    let impor = di(&format!(
        "/properti/{melati}/impor?simpan=true&setuju_data=true"
    ));
    let file = b"Nomor kamar;Lantai;Tipe kamar\nZ9;1;Standar";
    ditolak(u.unggah(&owner, &impor, file).await);
    let bangunan = u.get(&owner, &di(&format!("/properti/{melati}"))).await;
    let kamar = bangunan.harus(200).isi["kamar"][0]["id"].clone();
    let kamar = kamar.as_str().expect("id").to_owned();
    let arsip = di(&format!("/kamar/{kamar}/arsip"));
    u.kirim(&owner, "PUT", &arsip, json!({"diarsipkan": true}))
        .await
        .harus(204);
    u.kirim(&owner, "POST", &tambah, isi(&["C"]))
        .await
        .harus(204);
    let pulih = json!({"diarsipkan": false});
    ditolak(u.kirim(&owner, "PUT", &arsip, pulih).await);

    let undangan = di("/undangan");
    let penjaga = || json!({"peran": "penjaga", "properti": []});
    ditolak(u.kirim(&owner, "POST", &undangan, penjaga()).await);
    ditolak(u.get(&owner, &di("/laporan")).await);
    let ai = u.get(&owner, &di("/ai")).await.harus(200);
    assert_eq!(ai.isi["kuota"], 10);

    // Dasar: satu penjaga termasuk undangannya, dan laporan ringkas tanpa unduhan.
    pakai(&u, kos, "dasar", Some(10)).await;
    u.terima(&telanjur, "081200000001").await.harus(204);
    ditolak(u.kirim(&owner, "POST", &undangan, penjaga()).await);
    u.kirim(&owner, "PUT", &arsip, json!({"diarsipkan": false}))
        .await
        .harus(204);
    let l = u.get(&owner, &di("/laporan")).await.harus(200);
    assert_eq!(l.isi["lengkap"], false);
    assert_eq!(l.isi["tren"], json!([]));
    ditolak(u.get(&owner, &di("/laporan/transaksi")).await);

    pakai(&u, kos, "pro", Some(10)).await;
    u.kirim(&owner, "POST", &undangan, penjaga())
        .await
        .harus(201);
    let l = u.get(&owner, &di("/laporan")).await.harus(200);
    assert_eq!(l.isi["tren"].as_array().map(Vec::len), Some(6));
    assert_eq!(u.unduh(&owner, &di("/laporan/transaksi")).await.0, 200);
    let ai = u.get(&owner, &di("/ai")).await.harus(200);
    assert_eq!(ai.isi["kuota"], 75);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn tagihan_langganan_sampai_lunas(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    u.properti(&owner, kos, "Melati").await;
    let pangkal = format!("/organisasi/{kos}/langganan");
    let baca = || async { u.get(&owner, &pangkal).await.harus(200).isi };

    // Masa coba 30 hari, dan langganan berbayar belum dibuka.
    let awal = baca().await;
    assert_eq!(awal["keadaan"], "coba");
    let akhir_coba = hari_ini() + 30.days();
    assert_eq!(awal["sampai"], akhir_coba.to_string());
    u.kirim(&owner, "POST", &pangkal, beli("dasar", 1))
        .await
        .harus(409);

    let admin = admin(&u).await;
    u.kirim(&owner, "POST", &pangkal, beli("dasar", 2))
        .await
        .harus(422);
    u.kirim(&owner, "POST", &pangkal, beli("pro", 1))
        .await
        .harus(204);
    // Berubah pikiran sebelum membayar mengganti tagihannya.
    u.kirim(&owner, "POST", &pangkal, beli("dasar", 3))
        .await
        .harus(204);
    let l = baca().await;
    assert_eq!(l["tagihan"][0]["jumlah"], 180_000);
    assert_eq!(l["tagihan"][1]["status"], "batal");
    let faktur = l["tagihan"][0]["id"].as_str().expect("id").to_owned();
    let bayar = format!("{pangkal}/{faktur}/bayar");
    let pengirim = json!({"pengirim": "Budi"});
    u.kirim(&owner, "POST", &bayar, pengirim.clone())
        .await
        .harus(204);
    u.kirim(&owner, "POST", &bayar, pengirim.clone())
        .await
        .harus(404);
    // Selama diperiksa tidak bisa diganti atau dibatalkan.
    u.kirim(&owner, "POST", &pangkal, beli("pro", 1))
        .await
        .harus(409);
    u.kirim(
        &owner,
        "DELETE",
        &format!("{pangkal}/{faktur}"),
        Value::Null,
    )
    .await
    .harus(404);

    let konsol = u.get(&admin, "/admin").await.harus(200);
    assert_eq!(konsol.isi["tagihan"][0]["tagihan"]["pengirim"], "Budi");
    let di_admin = |apa: &str| format!("/admin/tagihan/{faktur}/{apa}");
    u.kirim(&admin, "POST", &di_admin("tolak"), json!({"alasan": ""}))
        .await
        .harus(422);
    let isi = json!({"alasan": "Belum masuk"});
    u.kirim(&admin, "POST", &di_admin("tolak"), isi)
        .await
        .harus(204);
    assert_eq!(baca().await["tagihan"][0]["catatan"], "Belum masuk");
    u.kirim(&owner, "POST", &bayar, pengirim).await.harus(204);
    // Ditekan dua kali bersamaan hanya menambah masa berlakunya sekali.
    let sahkan = di_admin("sahkan");
    let (satu, dua) = tokio::join!(
        u.kirim(&admin, "POST", &sahkan, Value::Null),
        u.kirim(&admin, "POST", &sahkan, Value::Null),
    );
    assert_eq!(satu.kode.as_u16() + dua.kode.as_u16(), 204 + 404);
    let l = baca().await;
    assert_eq!(
        (&l["paket"], &l["keadaan"]),
        (&json!("dasar"), &json!("aktif"))
    );
    // Sisa masa cobanya tidak hangus.
    let mulai = akhir_coba + 1.day();
    let sampai = mulai + 3.months() - 1.day();
    assert_eq!(l["sampai"], sampai.to_string());

    // Naik paket mulai hari ini, dan seluruh Dasar yang belum terpakai menjadi potongan.
    u.kirim(&owner, "POST", &pangkal, beli("pro", 1))
        .await
        .harus(422);
    u.kirim(&owner, "POST", &pangkal, beli("pro", 3))
        .await
        .harus(204);
    let l = baca().await;
    assert_eq!(l["tagihan"][0]["potongan"], 180_000);
    assert_eq!(l["tagihan"][0]["jumlah"], 270_000);
    let faktur = l["tagihan"][0]["id"].as_str().expect("id").to_owned();
    let sahkan = format!("/admin/tagihan/{faktur}/sahkan");
    u.kirim(&admin, "POST", &sahkan, Value::Null)
        .await
        .harus(204);
    let l = baca().await;
    assert_eq!(l["paket"], "pro");
    let sampai = hari_ini() + 3.months() - 1.day();
    assert_eq!(l["sampai"], sampai.to_string());

    // Tidak bisa turun selama yang mahal berjalan, dan kabarnya sampai ke owner.
    for paket in ["dasar", "gratis"] {
        u.kirim(&owner, "POST", &pangkal, beli(paket, 1))
            .await
            .harus(409);
    }
    let masuk = u
        .get(&owner, &format!("/organisasi/{kos}/notifikasi"))
        .await;
    assert_eq!(masuk.harus(200).isi["notifikasi"][0]["jenis"], "langganan");
    let tercatat: Vec<String> = sqlx::query_scalar("SELECT aksi FROM log_platform ORDER BY id")
        .fetch_all(&u.pool)
        .await
        .expect("log");
    assert_eq!(
        tercatat,
        [
            "cara_bayar_diatur",
            "faktur_ditolak",
            "faktur_disahkan",
            "faktur_disahkan"
        ]
    );

    let isi = json!({"hari": 10, "alasan": "Pelanggan pilot"});
    let path = format!("/admin/pelanggan/{kos}/perpanjang");
    u.kirim(&admin, "POST", &path, isi).await.harus(204);
    let sampai = (sampai + 10.days()).to_string();
    assert_eq!(baca().await["sampai"], sampai);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pelanggan_yang_berhenti_membawa_semua_datanya(pool: PgPool) {
    let u = Uji::baru(pool);
    let (lain, kos_lain) = u.owner("b@kos.id", "Kos B").await;
    u.properti(&lain, kos_lain, "Rahasia").await;
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let melati = u.properti(&owner, kos, "Melati").await;
    let bangunan = u
        .get(&owner, &format!("/organisasi/{kos}/properti/{melati}"))
        .await;
    let kamar = bantu::id(&bangunan.harus(200).isi["kamar"][0]["id"]);
    let mut isi = kontrak(kamar, "2026-01-31");
    // Rumus Excel di nama tidak boleh berjalan saat filenya dibuka.
    isi["data_penghuni"]["nama"] = json!("=1+1");
    let path = format!("/organisasi/{kos}/kontrak");
    let k = u.kirim(&owner, "POST", &path, isi).await.harus(201);
    let bayar = json!({"kunci": Uuid::new_v4(), "jumlah": 1000, "tanggal": "2026-02-01",
        "metode": "tunai", "berkas": null});
    let path = format!("/organisasi/{kos}/kontrak/{}/pembayaran", k.teks("id"));
    u.kirim(&owner, "POST", &path, bayar).await.harus(201);

    pakai(&u, kos, "pro", Some(-30)).await;
    let path = format!("/organisasi/{kos}/ekspor");
    let (kode, jenis, isi) = u.unduh(&owner, &path).await;
    assert_eq!((kode, jenis.as_str()), (200, "application/zip"));
    let mut zip = zip::ZipArchive::new(Cursor::new(isi)).expect("zip");
    let nama: Vec<String> = zip
        .file_names()
        .map(|n| n.expect("nama").into_owned())
        .collect();
    assert_eq!(nama.len(), 10);
    let mut baca = |nama: &str| {
        let mut teks = String::new();
        let mut file = zip.by_name(nama).expect(nama);
        file.read_to_string(&mut teks).expect("UTF-8");
        teks
    };
    assert!(baca("kamar.csv").contains("Melati"));
    assert!(baca("penghuni.csv").contains("'=1+1"));
    assert!(baca("kontrak.csv").contains("2026-01-31"));
    assert!(baca("pembayaran.csv").contains("2026-02-01"));
    assert_eq!(baca("barang.csv").lines().count(), 3);
    for n in &nama {
        assert!(!baca(n).contains("Rahasia"), "{n}");
    }
    let riwayat = u.get(&owner, &format!("/organisasi/{kos}/riwayat")).await;
    assert_eq!(riwayat.harus(200).isi[0]["aksi"], "data_diekspor");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn admin_hanya_melihat_dengan_izin_owner(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let melati = u.properti(&owner, kos, "Melati").await;
    u.kontrak(&owner, kos, melati).await;
    let admin = admin(&u).await;
    let konsol = u.get(&admin, "/admin").await.harus(200);
    assert!(!konsol.isi.to_string().contains("Sari"));
    let saya = |sesi: &str| {
        let sesi = sesi.to_owned();
        let u = &u;
        async move { u.get(&sesi, "/auth/saya").await.harus(200).isi }
    };
    assert_eq!(saya(&owner).await["admin"], false);
    let s = saya(&admin).await;
    assert_eq!(s["admin"], true);
    assert_eq!(s["organisasi"].as_array().map(Vec::len), Some(1));

    let path = format!("/organisasi/{kos}/bantuan");
    u.kirim(&owner, "POST", &path, json!({"jam": 500}))
        .await
        .harus(422);
    u.kirim(&owner, "POST", &path, json!({"jam": 24}))
        .await
        .harus(204);
    let s = saya(&admin).await;
    assert_eq!(s["organisasi"][1]["bantuan"], true);
    let daftar = format!("/organisasi/{kos}/kontrak");
    u.get(&admin, &daftar).await.harus(200);
    let b = u.get(&owner, &path).await.harus(200);
    assert_eq!(b.isi["akses"][0]["rute"], "GET /kontrak");
    assert_eq!(b.isi["akses"][0]["admin"], "admin@kos.id");

    // Izin yang habis waktunya dan admin yang dicabut sama-sama tertutup.
    sqlx::query("UPDATE izin_bantuan SET dibuat_pada = now() - interval '2 days', sampai = now() - interval '1 minute'")
        .execute(&u.pool)
        .await
        .expect("habis");
    u.get(&admin, &daftar).await.harus(404);
    u.kirim(&owner, "POST", &path, json!({"jam": 1}))
        .await
        .harus(204);
    u.get(&admin, &daftar).await.harus(200);
    let akun = Identitas::Email("admin@kos.id".into());
    langganan::atur_admin(&u.pool, &akun, false)
        .await
        .expect("cabut");
    u.get(&admin, &daftar).await.harus(404);
    u.get(&admin, "/admin").await.harus(404);
}

/// Masa coba hanya sekali untuk setiap orang.
#[sqlx::test(migrator = "MIGRASI")]
async fn usaha_kedua_tanpa_masa_coba(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let buat = |nama: &str| u.kirim(&owner, "POST", "/organisasi", json!({"nama": nama}));
    let ditolak = buat("Kos Dua").await.harus(409);
    assert_eq!(ditolak.isi["kode"], "batas_paket");
    pakai(&u, kos, "dasar", Some(10)).await;
    let dua = buat("Kos Dua").await.harus(201).teks("id");
    let path = format!("/organisasi/{dua}/langganan");
    let l = u.get(&owner, &path).await.harus(200);
    assert_eq!(l.isi["paket"], "gratis");
    buat("Kos Tiga").await.harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kos_kecil_turun_ke_gratis_dan_yang_besar_terkunci(pool: PgPool) {
    let u = Uji::baru(pool);
    let (kecil, kos_kecil) = u.owner("a@kos.id", "Kos A").await;
    u.properti(&kecil, kos_kecil, "Melati").await;
    let (besar, kos_besar) = u.owner("b@kos.id", "Kos B").await;
    let path = format!("/organisasi/{kos_besar}/properti");
    u.kirim(&besar, "POST", &path, panduan("Mawar", 2, 3))
        .await
        .harus(201);
    let kabar = |sesi: String, kos: Uuid| {
        let u = &u;
        async move {
            let path = format!("/organisasi/{kos}/notifikasi");
            let isi = u.get(&sesi, &path).await.harus(200).isi;
            isi["notifikasi"].as_array().expect("daftar").len()
        }
    };
    let jalan = || langganan::harian(&u.pool, hari_ini());

    // Belum ada cara membayar, jadi tidak ada yang boleh terkunci.
    pakai(&u, kos_besar, "pro", Some(-7)).await;
    jalan().await.expect("harian");
    assert_eq!(kabar(besar.clone(), kos_besar).await, 0);
    let path = format!("/organisasi/{kos_besar}/langganan");
    let l = u.get(&besar, &path).await.harus(200);
    assert_eq!(l.isi["sampai"], (hari_ini() + 30.days()).to_string());
    admin(&u).await;
    for (sisa, sudah) in [(8, 0), (7, 1), (6, 2), (1, 3), (-1, 4), (-7, 5)] {
        pakai(&u, kos_besar, "pro", Some(sisa)).await;
        // Setiap masa berlaku dan tahap hanya dikabarkan sekali.
        jalan().await.expect("harian");
        jalan().await.expect("harian lagi");
        assert_eq!(kabar(besar.clone(), kos_besar).await, sudah, "sisa {sisa}");
    }
    pakai(&u, kos_kecil, "pro", Some(-6)).await;
    pakai(&u, kos_besar, "pro", Some(-8)).await;
    jalan().await.expect("harian");
    let paket = |sesi: String, kos: Uuid| {
        let u = &u;
        async move {
            let l = u.get(&sesi, &format!("/organisasi/{kos}/langganan")).await;
            let isi = l.harus(200).isi;
            (isi["paket"].clone(), isi["keadaan"].clone())
        }
    };
    let tenggang = (json!("pro"), json!("tenggang"));
    assert_eq!(paket(kecil.clone(), kos_kecil).await, tenggang);
    pakai(&u, kos_kecil, "pro", Some(-7)).await;
    jalan().await.expect("harian");
    let gratis = (json!("gratis"), json!("aktif"));
    assert_eq!(paket(kecil, kos_kecil).await, gratis);
    let terkunci = (json!("pro"), json!("berakhir"));
    assert_eq!(paket(besar.clone(), kos_besar).await, terkunci);
    let s = u.get(&besar, "/auth/saya").await.harus(200);
    assert_eq!(s.isi["organisasi"][0]["terkunci"], true);
}
