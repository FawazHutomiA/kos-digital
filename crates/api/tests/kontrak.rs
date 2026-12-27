//! Penghuni dan kontrak, dari masuk sampai keluar.

mod bantu;

use bantu::{Jawaban, Uji, id, kontrak, panduan};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::MIGRASI;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Satu owner dengan satu lantai berisi beberapa kamar seharga Rp1.000.000.
struct Kos {
    u: Uji,
    owner: String,
    organisasi: Uuid,
    properti: Uuid,
    kamar: Vec<Uuid>,
}

/// Properti ujinya di zona WIB.
fn hari(geser: i64) -> Date {
    let ini = Offset::constant(7).to_datetime(Timestamp::now()).date();
    ini.saturating_add(geser.days())
}

fn teks(geser: i64) -> String {
    hari(geser).to_string()
}

impl Kos {
    async fn baru(pool: PgPool, kamar: i16) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let path = format!("/organisasi/{organisasi}/properti");
        let jawaban = u.kirim(&owner, "POST", &path, panduan("Melati", 1, kamar));
        let mut k = Self {
            properti: id(&jawaban.await.harus(201).isi["id"]),
            u,
            owner,
            organisasi,
            kamar: Vec::new(),
        };
        let b = k.bangunan(&k.owner).await;
        k.kamar = b["kamar"]
            .as_array()
            .expect("daftar kamar")
            .iter()
            .map(|k| id(&k["id"]))
            .collect();
        k
    }

    async fn dari(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> Jawaban {
        let path = format!("/organisasi/{}{path}", self.organisasi);
        self.u.kirim(sesi, metode, &path, isi).await
    }

    async fn kirim(&self, metode: &str, path: &str, isi: Value) -> Jawaban {
        self.dari(&self.owner, metode, path, isi).await
    }

    async fn bangunan(&self, sesi: &str) -> Value {
        let path = format!("/properti/{}", self.properti);
        self.dari(sesi, "GET", &path, Value::Null)
            .await
            .harus(200)
            .isi
    }

    async fn masuk(&self, kamar: usize, mulai: &str) -> Uuid {
        let isi = kontrak(self.kamar[kamar], mulai);
        id(&self.kirim("POST", "/kontrak", isi).await.harus(201).isi["id"])
    }

    async fn buka(&self, kontrak: Uuid) -> Value {
        let path = format!("/kontrak/{kontrak}");
        self.kirim("GET", &path, Value::Null).await.harus(200).isi
    }

    async fn hunian(&self) -> Vec<Value> {
        let b = self.bangunan(&self.owner).await;
        let kamar = b["kamar"].as_array().expect("daftar kamar");
        kamar.iter().map(|k| k["hunian"].clone()).collect()
    }

    /// Semua barang di kamar ini, dengan satu yang rusak.
    async fn periksa(&self, kamar: usize, biaya: i64) -> Value {
        let path = format!("/kamar/{}", self.kamar[kamar]);
        let k = self.kirim("GET", &path, Value::Null).await.harus(200).isi;
        let barang = k["barang"].as_array().expect("daftar barang");
        barang
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let rusak = i == 0 && biaya > 0;
                json!({
                    "barang": b["id"],
                    "kondisi": if rusak { "rusak" } else { "baik" },
                    "biaya": if rusak { biaya } else { 0 },
                })
            })
            .collect()
    }

    async fn penjaga(&self) -> String {
        let token = self
            .u
            .undang(&self.owner, self.organisasi, "penjaga", &[self.properti])
            .await;
        let masuk = self.u.terima(&token, "081200000001").await.harus(204);
        masuk.cookie.expect("masuk")
    }
}

fn ubah(mut isi: Value, kolom: &str, nilai: Value) -> Value {
    isi[kolom] = nilai;
    isi
}

#[track_caller]
fn salah(jawaban: Jawaban, kolom: &str) {
    let jawaban = jawaban.harus(422);
    assert_eq!(jawaban.isi["kolom"], kolom, "{jawaban:?}");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn dua_kontrak_bersamaan_hanya_satu_yang_diterima(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool, 1).await;
    let isi = kontrak(k.kamar[0], "2026-01-31");
    let kirim = || k.kirim("POST", "/kontrak", isi.clone());
    let hasil = tokio::join!(kirim(), kirim(), kirim(), kirim());
    let mut kode = [hasil.0, hasil.1, hasil.2, hasil.3].map(|j| j.kode.as_u16());
    kode.sort_unstable();
    assert_eq!(kode, [201, 409, 409, 409]);
    // Yang ditolak tidak meninggalkan data pribadi.
    let penghuni: i64 = sqlx::query_scalar("SELECT count(*) FROM penghuni")
        .fetch_one(&k.u.pool)
        .await?;
    assert_eq!(penghuni, 1);

    // Database tetap menolak walaupun penguncian di aplikasi terlewat.
    let ganda = sqlx::query(
        "INSERT INTO kontrak (organisasi_id, penghuni_id, kamar_id, status, mulai, tanggal_tagih, jaminan, dibuat_oleh)
         SELECT organisasi_id, penghuni_id, kamar_id, status, mulai, tanggal_tagih, jaminan, dibuat_oleh FROM kontrak",
    )
    .execute(&k.u.pool)
    .await
    .expect_err("kontrak kedua");
    assert!(
        ganda
            .as_database_error()
            .is_some_and(|d| d.is_unique_violation())
    );
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn harga_tipe_tidak_mengubah_kontrak(pool: PgPool) {
    let k = Kos::baru(pool, 1).await;
    let kontrak = k.masuk(0, "2026-01-31").await;
    let tipe = id(&k.bangunan(&k.owner).await["tipe"][0]["id"]);
    let isi = json!({"nama": "Standar", "lebar_cm": 300, "panjang_cm": 400, "harga": 2_000_000, "barang": ["kasur"]});
    k.kirim("PUT", &format!("/tipe/{tipe}"), isi)
        .await
        .harus(204);
    let isi = k.buka(kontrak).await;
    assert_eq!(isi["harga"], 1_000_000);
    assert_eq!(isi["tanggal_tagih"], 31);
    assert_eq!(k.bangunan(&k.owner).await["kamar"][0]["harga"], 2_000_000);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn isian_kontrak_diperiksa(pool: PgPool) {
    let k = Kos::baru(pool, 1).await;
    let benar = kontrak(k.kamar[0], "2026-01-31");
    let orang = |hp: &str, wali: Value| json!({"nama": "Sari", "nomor_hp": hp, "wali": wali});
    for (kolom, nilai, ditunjuk) in [
        ("setuju_data", json!(false), "setuju_data"),
        ("data_penghuni", Value::Null, "nama"),
        ("data_penghuni", orang("123", Value::Null), "nomor_hp"),
        (
            "data_penghuni",
            orang("081234567890", json!({"nama": "Ibu", "nomor_hp": "x"})),
            "wali_nomor_hp",
        ),
        ("mulai", json!("2926-01-31"), "mulai"),
        ("sampai", json!("2026-01-31"), "sampai"),
        ("sampai", json!("2126-01-31"), "sampai"),
        ("periode_bulan", json!(2), "periode_bulan"),
        ("tanggal_tagih", json!(32), "tanggal_tagih"),
        ("harga", json!(-1), "harga"),
        ("jaminan", json!(-1), "jaminan"),
    ] {
        let isi = ubah(benar.clone(), kolom, nilai);
        salah(k.kirim("POST", "/kontrak", isi).await, ditunjuk);
    }
    assert_eq!(k.hunian().await, ["kosong"]);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn keluar_menghitung_jaminan_dan_menyimpan_riwayat(pool: PgPool) {
    let k = Kos::baru(pool, 1).await;
    let kontrak = k.masuk(0, "2026-01-31").await;
    let path = format!("/kontrak/{kontrak}/akhiri");
    let isi = json!({
        "tanggal": teks(0),
        "pemeriksaan": k.periksa(0, 200_000).await,
        "potongan": [{"keterangan": "Sewa  bulan terakhir", "jumlah": 400_000}],
    });

    let kurang = ubah(isi.clone(), "pemeriksaan", json!([]));
    k.kirim("POST", &path, kurang).await.harus(409);
    let besok = ubah(isi.clone(), "tanggal", json!(teks(1)));
    salah(k.kirim("POST", &path, besok).await, "tanggal");
    let nol = ubah(
        isi.clone(),
        "potongan",
        json!([{"keterangan": "x", "jumlah": 0}]),
    );
    salah(k.kirim("POST", &path, nol).await, "potongan");
    assert_eq!(k.hunian().await, ["terisi"]);

    // Tombol yang tertekan dua kali hanya mencatat satu.
    let (satu, dua) = tokio::join!(
        k.kirim("POST", &path, isi.clone()),
        k.kirim("POST", &path, isi.clone())
    );
    let mut kode = [satu.kode.as_u16(), dua.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 409]);

    // Riwayat dan sisa kewajiban tetap ada setelah kamarnya ditempati orang lain.
    k.masuk(0, &teks(0)).await;
    let lama = k.buka(kontrak).await;
    assert_eq!(lama["tahap"], "selesai");
    assert_eq!(lama["berakhir"], teks(0));
    assert_eq!(lama["harga"], 1_000_000);
    let keluar = &lama["keluar"];
    assert_eq!(keluar["jumlah_potongan"], 600_000);
    assert_eq!(keluar["dikembalikan"], 0);
    assert_eq!(keluar["kurang"], 100_000);
    assert_eq!(keluar["potongan"][0]["keterangan"], "Sewa bulan terakhir");
    assert_eq!(keluar["barang"].as_array().map(Vec::len), Some(2));
    let daftar = k.kirim("GET", "/kontrak", Value::Null).await.harus(200).isi;
    assert_eq!(daftar.as_array().map(Vec::len), Some(2));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pindah_dan_perpanjang_menyimpan_ketentuan_lama(pool: PgPool) {
    let k = Kos::baru(pool, 3).await;
    let kontrak = k.masuk(0, "2026-01-31").await;
    k.masuk(2, "2026-01-31").await;
    let kirim = async |aksi: &str, isi: Value| {
        let path = format!("/kontrak/{kontrak}/{aksi}");
        k.kirim("POST", &path, isi).await
    };

    // Harga baru mulai bulan depan tidak mengubah harga hari ini.
    let isi =
        json!({"sampai": teks(400), "berlaku": teks(30), "harga": 1_200_000, "periode_bulan": 3});
    kirim("perpanjang", isi.clone()).await.harus(204);
    let r = k.buka(kontrak).await;
    assert_eq!(r["harga"], 1_000_000);
    assert_eq!(r["sisa_hari"], 400);
    assert_eq!(r["ketentuan"][1]["harga"], 1_200_000);
    let lampau = ubah(isi, "berlaku", json!("2026-01-30"));
    salah(kirim("perpanjang", lampau).await, "berlaku");

    let ke =
        |kamar: usize| json!({"kamar": k.kamar[kamar], "tanggal": teks(0), "harga": 1_100_000});
    kirim("pindah", ke(2)).await.harus(409);
    salah(kirim("pindah", ke(0)).await, "kamar");
    let besok = ubah(ke(1), "tanggal", json!(teks(1)));
    salah(kirim("pindah", besok).await, "tanggal");
    kirim("pindah", ke(1)).await.harus(204);
    assert_eq!(k.hunian().await, ["kosong", "terisi", "terisi"]);
    let r = k.buka(kontrak).await;
    assert_eq!(r["nomor"], "102");
    assert_eq!(r["jaminan"], 500_000);
    // Harga yang tadinya dijadwalkan diganti harga kamar baru.
    let ketentuan = r["ketentuan"].as_array().expect("ketentuan");
    let ringkas: Vec<_> = ketentuan
        .iter()
        .map(|t| (t["nomor"].as_str(), t["harga"].as_i64()))
        .collect();
    assert_eq!(
        ringkas,
        [
            (Some("101"), Some(1_000_000)),
            (Some("102"), Some(1_100_000))
        ]
    );
}

#[sqlx::test(migrator = "MIGRASI")]
async fn status_kamar_mengikuti_kontrak(pool: PgPool) {
    let k = Kos::baru(pool, 2).await;
    assert_eq!(k.hunian().await, ["kosong", "kosong"]);
    let depan = k.masuk(0, &teks(10)).await;
    let aktif = k.masuk(1, "2026-01-31").await;
    assert_eq!(k.hunian().await, ["dipesan", "terisi"]);

    let rencana = format!("/kontrak/{aktif}/rencana-keluar");
    let tanggal = |t: Value| json!({"tanggal": t});
    salah(
        k.kirim("PUT", &rencana, tanggal(json!(teks(-1)))).await,
        "tanggal",
    );
    k.kirim("PUT", &rencana, tanggal(json!(teks(20))))
        .await
        .harus(204);
    assert_eq!(k.hunian().await, ["dipesan", "akan_kosong"]);
    k.kirim("PUT", &rencana, tanggal(Value::Null))
        .await
        .harus(204);
    assert_eq!(k.hunian().await, ["dipesan", "terisi"]);

    // Kamar yang dipakai tidak bisa diarsipkan.
    let arsip = format!("/kamar/{}/arsip", k.kamar[0]);
    let isi = json!({"diarsipkan": true});
    k.kirim("PUT", &arsip, isi.clone()).await.harus(409);

    // Yang belum masuk dibatalkan, yang sudah masuk diakhiri.
    let alasan = json!({"alasan": "Tidak jadi"});
    let akhiri = json!({"tanggal": teks(0), "pemeriksaan": [], "potongan": []});
    k.kirim("POST", &format!("/kontrak/{depan}/akhiri"), akhiri)
        .await
        .harus(409);
    k.kirim(
        "POST",
        &format!("/kontrak/{aktif}/batalkan"),
        alasan.clone(),
    )
    .await
    .harus(409);
    k.kirim("POST", &format!("/kontrak/{depan}/batalkan"), alasan)
        .await
        .harus(204);
    assert_eq!(k.hunian().await, ["kosong", "terisi"]);
    k.kirim("PUT", &arsip, isi).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penjaga_mengusulkan_dan_owner_memutuskan(pool: PgPool) {
    let k = Kos::baru(pool, 2).await;
    let penjaga = k.penjaga().await;
    // Nominal dari penjaga yang tidak boleh melihatnya diabaikan.
    let isi = ubah(kontrak(k.kamar[0], "2026-01-31"), "harga", json!(1));
    let usul = async || {
        let jawaban = k.dari(&penjaga, "POST", "/kontrak", isi.clone()).await;
        id(&jawaban.harus(201).isi["id"])
    };
    let (satu, dua) = (usul().await, usul().await);
    assert_eq!(k.hunian().await, ["kosong", "kosong"]);
    let r = k.buka(satu).await;
    assert_eq!(
        (&r["tahap"], &r["harga"], &r["jaminan"]),
        (&json!("usulan"), &json!(1_000_000), &json!(0))
    );
    let dilihat = k
        .dari(&penjaga, "GET", &format!("/kontrak/{satu}"), Value::Null)
        .await
        .harus(200)
        .isi;
    assert_eq!(dilihat["data_penghuni"]["nomor_hp"], "+6281234567890");
    for nominal in [
        &dilihat["harga"],
        &dilihat["jaminan"],
        &dilihat["ketentuan"][0]["harga"],
    ] {
        assert!(nominal.is_null(), "{dilihat}");
    }

    let setuju = json!({"harga": 900_000, "jaminan": 300_000});
    let setujui = |kontrak: Uuid| {
        let path = format!("/kontrak/{kontrak}/setujui");
        let isi = setuju.clone();
        let k = &k;
        async move { k.kirim("POST", &path, isi).await }
    };
    // Dua usulan untuk kamar yang sama disetujui bersamaan.
    let (a, b) = tokio::join!(setujui(satu), setujui(dua));
    let mut kode = [a.kode.as_u16(), b.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 409]);
    let (diterima, sisa) = if a.kode == 204 {
        (satu, dua)
    } else {
        (dua, satu)
    };
    let r = k.buka(diterima).await;
    assert_eq!(
        (&r["harga"], &r["jaminan"]),
        (&json!(900_000), &json!(300_000))
    );
    setujui(diterima).await.harus(409);

    // Penjaga boleh menarik usulannya sendiri, tetapi tidak kontrak yang sudah disetujui.
    let alasan = json!({"alasan": "Tidak jadi"});
    let batal = |kontrak: Uuid| format!("/kontrak/{kontrak}/batalkan");
    k.dari(&penjaga, "POST", &batal(diterima), alasan.clone())
        .await
        .harus(403);
    k.dari(&penjaga, "POST", &batal(sisa), alasan)
        .await
        .harus(204);
    assert_eq!(k.buka(sisa).await["alasan_batal"], "Tidak jadi");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penghuni_hanya_melihat_miliknya(pool: PgPool) {
    let k = Kos::baru(pool, 3).await;
    let sesi =
        k.u.penghuni(&k.owner, k.organisasi, k.properti, "081200000002")
            .await;
    let lain = kontrak(k.kamar[1], "2026-01-31");
    let lain = ubah(
        lain,
        "data_penghuni",
        json!({"nama": "Rahasia", "nomor_hp": "081999999999", "wali": null}),
    );
    let lain = id(&k.kirim("POST", "/kontrak", lain).await.harus(201).isi["id"]);

    let b = k.bangunan(&sesi).await;
    let teks_b = b.to_string();
    assert_eq!(b["kamar"].as_array().map(Vec::len), Some(3));
    assert_eq!(b["kamar"][0]["nomor"], "101");
    assert_eq!(b["kamar"][0]["hunian"], "terisi");
    for (i, tamu) in [1, 2].into_iter().zip(["102", "103"]) {
        assert_eq!(b["kamar"][i]["nomor"], "");
        assert!(b["kamar"][i]["hunian"].is_null());
        // Dengan kutip, karena angka yang sama bisa muncul di tengah ID acak.
        assert!(!teks_b.contains(&format!("\"{tamu}\"")));
        assert!(!teks_b.contains(&k.kamar[i].to_string()));
    }
    assert!(!teks_b.contains("Rahasia") && !teks_b.contains("1000000"));

    let daftar = k
        .dari(&sesi, "GET", "/kontrak", Value::Null)
        .await
        .harus(200)
        .isi;
    assert_eq!(daftar.as_array().map(Vec::len), Some(1));
    let milik = id(&daftar[0]["id"]);
    let r = k
        .dari(&sesi, "GET", &format!("/kontrak/{milik}"), Value::Null)
        .await
        .harus(200)
        .isi;
    assert_eq!(r["harga"], 1_000_000);
    for path in [
        format!("/kontrak/{lain}"),
        format!("/kamar/{}", k.kamar[1]),
        format!("/kamar/{}", k.kamar[2]),
    ] {
        k.dari(&sesi, "GET", &path, Value::Null).await.harus(404);
    }

    // Setelah keluar ia masih melihat riwayatnya, tetapi bukan lagi kamarnya.
    let isi = json!({"tanggal": teks(0), "pemeriksaan": k.periksa(0, 0).await, "potongan": []});
    k.kirim("POST", &format!("/kontrak/{milik}/akhiri"), isi)
        .await
        .harus(204);
    let r = k
        .dari(&sesi, "GET", &format!("/kontrak/{milik}"), Value::Null)
        .await
        .harus(200)
        .isi;
    assert_eq!(r["keluar"]["dikembalikan"], 500_000);
    for path in [
        format!("/properti/{}", k.properti),
        format!("/kamar/{}", k.kamar[0]),
    ] {
        k.dari(&sesi, "GET", &path, Value::Null).await.harus(404);
    }
}

#[sqlx::test(migrator = "MIGRASI")]
async fn undangan_penghuni_tidak_bisa_merebut_data(pool: PgPool) {
    let k = Kos::baru(pool, 2).await;
    let kontrak = k.masuk(0, "2026-01-31").await;
    let (u, org) = (&k.u, k.organisasi);
    let pertama = u.undang_penghuni(&k.owner, org, kontrak).await;
    let tercecer = u.undang_penghuni(&k.owner, org, kontrak).await;
    let sesi = u.terima(&pertama, "081200000002").await.harus(204);
    let sesi = sesi.cookie.expect("masuk");
    u.terima(&tercecer, "081200000003").await.harus(410);
    u.masuk("081200000003", bantu::SANDI).await.harus(401);

    // Akun yang sama bisa disambungkan ke data kedua, misalnya wali dua anak.
    let kedua = k.masuk(1, "2026-01-31").await;
    let token = json!({"token": u.undang_penghuni(&k.owner, org, kedua).await});
    u.kirim(&sesi, "POST", "/undangan/gabung", token)
        .await
        .harus(204);
    let daftar = k.dari(&sesi, "GET", "/kontrak", Value::Null).await;
    assert_eq!(daftar.isi.as_array().map(Vec::len), Some(2));

    // Penghuni yang kembali memakai data lamanya, tanpa persetujuan baru.
    let penghuni = k.buka(kontrak).await["penghuni"].clone();
    let isi = json!({"tanggal": teks(0), "pemeriksaan": k.periksa(0, 0).await, "potongan": []});
    k.kirim("POST", &format!("/kontrak/{kontrak}/akhiri"), isi)
        .await
        .harus(204);
    let lagi = ubah(bantu::kontrak(k.kamar[0], &teks(0)), "penghuni", penghuni);
    let lagi = ubah(lagi, "setuju_data", json!(false));
    k.kirim("POST", "/kontrak", lagi).await.harus(201);
}
