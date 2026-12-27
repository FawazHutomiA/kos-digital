//! Laporan harus sama dengan transaksinya, dan impor tidak boleh setengah jadi.

mod bantu;

use std::collections::HashMap;

use bantu::{Jawaban, Uji, id};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::MIGRASI;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn hari_ini() -> Date {
    Offset::constant(7).to_datetime(Timestamp::now()).date()
}

fn hari(geser: i64) -> String {
    hari_ini().saturating_add(geser.days()).to_string()
}

struct Kos {
    u: Uji,
    owner: String,
    organisasi: Uuid,
    pangkal: String,
}

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        Self {
            u,
            owner,
            organisasi,
            pangkal: format!("/organisasi/{organisasi}"),
        }
    }

    async fn kirim(&self, metode: &str, path: &str, isi: Value) -> Jawaban {
        let path = format!("{}{path}", self.pangkal);
        self.u.kirim(&self.owner, metode, &path, isi).await
    }

    async fn get(&self, path: &str) -> Value {
        self.kirim("GET", path, Value::Null).await.harus(200).isi
    }

    /// Properti satu lantai dengan sekian kamar.
    async fn properti(&self, nama: &str, kamar: i16) -> (Uuid, Vec<Uuid>) {
        let isi = bantu::panduan(nama, 1, kamar);
        let p = self.kirim("POST", "/properti", isi).await.harus(201);
        let p = id(&p.isi["id"]);
        let b = self.get(&format!("/properti/{p}")).await;
        let kamar = b["kamar"].as_array().expect("kamar");
        (p, kamar.iter().map(|k| id(&k["id"])).collect())
    }

    /// Baris CSV tanpa judul. Kuncinya judul kolom.
    async fn csv(&self, jenis: &str, bulan: &str) -> Vec<HashMap<String, String>> {
        let path = format!("{}/laporan/{jenis}?bulan={bulan}", self.pangkal);
        let (kode, tipe, isi) = self.u.unduh(&self.owner, &path).await;
        assert_eq!((kode, tipe.as_str()), (200, "text/csv; charset=utf-8"));
        let isi = String::from_utf8(isi).expect("UTF-8");
        let mut baris = isi.trim_start_matches('\u{feff}').lines();
        let judul: Vec<_> = baris.next().expect("judul").split(';').collect();
        baris
            .map(|b| {
                let sel = b.split(';').map(str::to_owned);
                judul.iter().map(|j| (*j).to_owned()).zip(sel).collect()
            })
            .collect()
    }

    async fn impor(&self, properti: Uuid, pilihan: &str, isi: &str) -> Jawaban {
        let path = format!("{}/properti/{properti}/impor?{pilihan}", self.pangkal);
        self.u.unggah(&self.owner, &path, isi.as_bytes()).await
    }

    async fn hitung(&self, tabel: &'static str) -> i64 {
        let sql = format!("SELECT count(*) FROM {tabel}");
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&self.u.pool)
            .await
            .expect("hitung")
    }
}

const PRATINJAU: &str = "simpan=false&setuju_data=false";
const SIMPAN: &str = "simpan=true&setuju_data=true";

fn jumlah(baris: &[HashMap<String, String>], kolom: &str) -> i64 {
    baris
        .iter()
        .filter_map(|b| b[kolom].parse::<i64>().ok())
        .sum()
}

#[sqlx::test(migrator = "MIGRASI")]
async fn jumlah_laporan_sama_dengan_transaksinya(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let (melati, kamar) = k.properti("Melati", 3).await;
    let (mawar, _) = k.properti("=Mawar", 1).await;
    let bulan = hari_ini().strftime("%Y-%m").to_string();

    // Dua penghuni: satu tetap, satu keluar hari ini dengan kerusakan.
    let mut kontrak = Vec::new();
    for kamar in &kamar[..2] {
        let isi = bantu::kontrak(*kamar, &hari(-20));
        let baru = k.kirim("POST", "/kontrak", isi).await.harus(201);
        kontrak.push(id(&baru.isi["id"]));
    }
    let bayar = |jumlah: i64| json!({"kunci": Uuid::new_v4(), "jumlah": jumlah, "tanggal": hari(0), "metode": "tunai", "berkas": null});
    let path = format!("/kontrak/{}/pembayaran", kontrak[0]);
    k.kirim("POST", &path, bayar(300_000)).await.harus(201);
    // Yang dibatalkan tidak dihitung.
    let batal = k.kirim("POST", &path, bayar(70_000)).await.harus(201);
    let batal = format!("/pembayaran/{}/batalkan", id(&batal.isi["id"]));
    k.kirim("POST", &batal, json!({"alasan": "Salah"}))
        .await
        .harus(204);
    let path = format!("/kontrak/{}/akhiri", kontrak[1]);
    let isi = json!({
        "tanggal": hari(0), "alasan": "Pindah kota", "pemeriksaan": pemeriksaan(&k, kamar[1]).await,
        "potongan": [{"keterangan": "Kunci hilang", "jumlah": 50_000}],
    });
    let akhir = k.kirim("POST", &path, isi).await;
    assert!(akhir.kode.is_success(), "{akhir:?}");

    for (properti, jumlah) in [(melati, 40_000), (mawar, 25_000), (melati, 9_000)] {
        let isi = json!({
            "kunci": Uuid::new_v4(), "properti": properti, "kategori": "listrik", "tanggal": hari(0),
            "jumlah": jumlah, "catatan": "Token", "berkas": null,
        });
        let catat = k.kirim("POST", "/pengeluaran", isi).await.harus(201);
        if jumlah == 9_000 {
            let path = format!("/pengeluaran/{}/batalkan", id(&catat.isi["id"]));
            k.kirim("POST", &path, json!({"alasan": "Dobel"}))
                .await
                .harus(204);
        }
    }

    let l = k.get(&format!("/laporan?bulan={bulan}")).await;
    let semua = &l["jumlah"];
    let angka = |nama: &str| semua[nama].as_i64().expect("angka");
    let transaksi = k.csv("transaksi", &bulan).await;
    assert_eq!(angka("tunai"), 300_000);
    assert_eq!(angka("ganti_rugi"), 50_000);
    assert_eq!(angka("pengeluaran"), 65_000);
    assert_eq!(angka("pemasukan"), jumlah(&transaksi, "Masuk"));
    assert_eq!(angka("pengeluaran"), jumlah(&transaksi, "Keluar"));
    assert_eq!(angka("laba"), angka("pemasukan") - angka("pengeluaran"));
    assert_eq!(
        l["pengeluaran"],
        json!([{"kategori": "listrik", "jumlah": 65_000}])
    );
    assert_eq!(l["tren"][5]["laba"], semua["laba"]);
    assert_eq!(l["tren"].as_array().expect("tren").len(), 6);

    // Tunggakannya sama dengan halaman tagihan, dan kelompok umurnya habis dibagi.
    let tagihan = k.get("/tagihan").await;
    let sisa: i64 = tagihan
        .as_array()
        .or_else(|| tagihan["kontrak"].as_array())
        .expect("daftar tagihan")
        .iter()
        .map(|t| t["tunggakan"].as_i64().unwrap_or(0))
        .sum();
    assert!(sisa > 0);
    assert_eq!(angka("tunggakan"), sisa);
    let umur = l["umur"].as_array().expect("umur");
    let jumlah_umur: i64 = umur.iter().filter_map(|u| u["jumlah"].as_i64()).sum();
    assert_eq!(jumlah_umur, sisa);
    assert_eq!(jumlah(&k.csv("tunggakan", &bulan).await, "Sisa"), sisa);

    // Perbandingan properti dijumlahkan menjadi angka keseluruhan, di layar dan di CSV.
    let ringkasan = k.csv("ringkasan", &bulan).await;
    for (kolom, nama) in [
        ("Kamar", "kamar"),
        ("Terisi", "terisi"),
        ("Pemasukan", "pemasukan"),
        ("Pengeluaran", "pengeluaran"),
        ("Laba", "laba"),
        ("Tunggakan hari ini", "tunggakan"),
    ] {
        let per: i64 = l["properti"]
            .as_array()
            .expect("properti")
            .iter()
            .filter_map(|p| p["angka"][nama].as_i64())
            .sum();
        assert_eq!(per, angka(nama), "{nama}");
        assert_eq!(jumlah(&ringkasan, kolom), angka(nama), "{nama}");
    }
    // Yang keluar hari ini tidak lagi menghuni.
    assert_eq!((angka("kamar"), angka("terisi")), (4, 1));
    let hunian = k.csv("hunian", &bulan).await;
    assert_eq!(hunian.len(), 4);
    assert!(hunian.iter().any(|h| h["Properti"] == "'=Mawar"));

    // Bulan lain tidak ikut, dan yang belum datang ditolak.
    let lalu = hari_ini().first_of_month().saturating_sub(1.day());
    let lalu = k
        .get(&format!("/laporan?bulan={}", lalu.strftime("%Y-%m")))
        .await;
    assert_eq!(lalu["jumlah"]["pemasukan"], 0);
    for salah in ["2999-01", "abc", "2026-13"] {
        let path = format!("/laporan?bulan={salah}");
        k.kirim("GET", &path, Value::Null).await.harus(422);
    }
    let riwayat = k.get("/riwayat").await.to_string();
    assert!(riwayat.contains("laporan_diunduh"));
}

async fn pemeriksaan(k: &Kos, kamar: Uuid) -> Vec<Value> {
    let r = k.get(&format!("/kamar/{kamar}")).await;
    let barang = r["barang"].as_array().expect("barang");
    barang
        .iter()
        .map(|b| json!({"barang": b["id"], "kondisi": "baik", "biaya": 0}))
        .collect()
}

#[sqlx::test(migrator = "MIGRASI")]
async fn barang_boros_dijumlahkan_per_barang(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let (_, kamar) = k.properti("Melati", 2).await;
    sqlx::query("UPDATE barang SET dipasang = NULL")
        .execute(&k.u.pool)
        .await
        .expect("tanpa tanggal pasang");
    for (i, biaya) in [(0, 100_000), (1, 150_000), (0, 80_000)] {
        let r = k.get(&format!("/kamar/{}", kamar[i])).await;
        let barang = r["barang"].as_array().expect("barang");
        let ac = barang.iter().find(|b| b["jenis"] == "ac").expect("AC");
        let path = format!("/barang/{}/servis", id(&ac["id"]));
        let isi = json!({
            "kunci": Uuid::new_v4(), "tanggal": hari(0), "jumlah": biaya, "catatan": "Cuci",
            "berkas": null, "keluhan": null,
        });
        let j = k.kirim("POST", &path, isi).await;
        assert!(j.kode.is_success(), "{j:?}");
    }
    let l = k.get("/laporan").await;
    let ringkas: Vec<_> = l["barang"]
        .as_array()
        .expect("barang")
        .iter()
        .map(|b| (b["nomor"].clone(), b["kali"].clone(), b["biaya"].clone()))
        .collect();
    assert_eq!(
        ringkas,
        [
            (json!("101"), json!(2), json!(180_000)),
            (json!("102"), json!(1), json!(150_000))
        ]
    );
}

#[sqlx::test(migrator = "MIGRASI")]
async fn contoh_impor_tersimpan_ke_properti_kosong(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let mut isi = bantu::panduan("Melati", 1, 0);
    isi["harga"] = json!(1_500_000);
    let p = k.kirim("POST", "/properti", isi).await.harus(201);
    let p = id(&p.isi["id"]);
    let contoh = include_str!("../../../apps/web/public/contoh-impor.csv");
    // Tipe di contoh sama dengan nama tipe yang dibuat panduan awal.
    let lihat = k.impor(p, PRATINJAU, contoh).await.harus(200).isi;
    assert_eq!(lihat["baris_salah"], 0, "{lihat}");
    assert_eq!(lihat["tersimpan"], false);
    assert_eq!((k.hitung("kamar").await, k.hitung("kontrak").await), (0, 0));

    let tanpa = k.impor(p, "simpan=true&setuju_data=false", contoh).await;
    assert_eq!(tanpa.harus(422).isi["kolom"], "setuju_data");
    assert_eq!(k.hitung("kamar").await, 0);

    let simpan = k.impor(p, SIMPAN, contoh).await.harus(200).isi;
    assert_eq!(simpan["tersimpan"], true);
    assert_eq!(
        (&simpan["kamar_baru"], &simpan["penghuni_baru"]),
        (&json!(3), &json!(2))
    );
    assert_eq!(k.hitung("kamar").await, 3);
    assert_eq!(k.hitung("kontrak WHERE status = 'aktif'").await, 2);
    assert!(k.hitung("tagihan").await >= 2);
    assert_eq!(k.hitung("kamar WHERE harga_khusus = 1750000").await, 1);
    assert_eq!(k.hitung("penghuni WHERE wali_nama IS NOT NULL").await, 1);

    // File yang sama tidak bisa masuk dua kali.
    let ulang = k.impor(p, SIMPAN, contoh).await.harus(200).isi;
    assert_eq!(
        (&ulang["tersimpan"], &ulang["baris_salah"]),
        (&json!(false), &json!(2))
    );
    assert_eq!(k.hitung("kontrak").await, 2);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn impor_yang_sebagian_salah_menyebut_baris_dan_tidak_menyimpan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let (p, _) = k.properti("Melati", 1).await;
    let sebelum = (k.hitung("kamar").await, k.hitung("penghuni").await);
    let isi = "\
Nomor kamar;Lantai;Nama penghuni;Nomor HP;Mulai tinggal;Harga sewa;Nomor KTP
201;1;Sari;081234567890;01/01/2026;;123
202;9;;;;;
203;1;Budi;12;kemarin;abc;
;1;;;;;
204;1;;081234567891;;;
201;1;;;;;
205;1;Dewi;081234567892;;;
101;2;;;;;
";
    let hasil = k.impor(p, SIMPAN, isi).await.harus(200).isi;
    assert_eq!(hasil["tersimpan"], false);
    assert_eq!(hasil["kolom_dilewati"], json!(["Nomor KTP"]));
    assert!(!hasil.to_string().contains("123\""));
    let salah: Vec<(i64, Vec<&str>)> = hasil["baris"]
        .as_array()
        .expect("baris")
        .iter()
        .map(|b| {
            let galat = b["galat"].as_array().expect("galat");
            let kolom = galat.iter().filter_map(|g| g["kolom"].as_str()).collect();
            (b["baris"].as_i64().expect("nomor"), kolom)
        })
        .collect();
    assert_eq!(
        salah,
        [
            (2, vec![]),
            (3, vec!["Lantai"]),
            (4, vec!["Nomor HP", "Mulai tinggal", "Harga sewa"]),
            (5, vec!["Nomor kamar"]),
            (6, vec!["Nama penghuni"]),
            (7, vec!["Nomor kamar"]),
            (8, vec!["Mulai tinggal"]),
            (9, vec!["Lantai"]),
        ]
    );
    let sesudah = (k.hitung("kamar").await, k.hitung("penghuni").await);
    assert_eq!(sesudah, sebelum);
    assert_eq!(k.hitung("kontrak").await, 0);

    // Kesalahan pada filenya sendiri.
    for isi in [
        "",
        "Nama;HP\nSari;1",
        "Kamar;Nomor kamar\n1;1",
        "Nomor kamar\n\n",
        "%PDF-1.7",
    ] {
        let j = k.impor(p, PRATINJAU, isi).await.harus(422);
        assert_eq!(j.isi["kolom"], "berkas", "{isi}");
    }
    let besar = "x".repeat(1024 * 1024 + 1);
    k.impor(p, PRATINJAU, &besar).await.harus(422);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn impor_memakai_kamar_dan_orang_yang_sudah_ada(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let (p, _) = k.properti("Melati", 2).await;
    k.u.kontrak(&k.owner, k.organisasi, p).await;
    // Sari sudah tercatat di kamar 101 dan menyewa 102 juga. Dewi menyewa dua kamar baru.
    let isi = "\
Nomor kamar,Lantai,Nama penghuni,No. HP,Mulai
102,,sari,6281234567890,2026-02-01
103,1,Dewi,081234567899,2026-02-01
104,1,Dewi,081234567899,2026-02-01
";
    let hasil = k.impor(p, SIMPAN, isi).await.harus(200).isi;
    assert_eq!(hasil["tersimpan"], true, "{hasil}");
    assert_eq!(hasil["baris"][0]["penghuni"]["sudah_tercatat"], true);
    assert_eq!(hasil["baris"][0]["kamar_baru"], false);
    assert_eq!(k.hitung("penghuni").await, 2);
    assert_eq!(k.hitung("kontrak").await, 4);
    let terisi = k.impor(
        p,
        SIMPAN,
        "Kamar,Nama,HP,Mulai\n102,Budi,081234567811,2026-03-01",
    );
    let terisi = terisi.await.harus(200).isi;
    assert_eq!(terisi["baris"][0]["galat"][0]["kolom"], "Nama penghuni");
    // Tidak ada yang baru untuk disimpan.
    k.impor(p, SIMPAN, "Kamar\n101").await.harus(422);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pemakaian_hanya_menyimpan_jumlah(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let (p, _) = k.properti("Melati", 1).await;
    let penghuni =
        k.u.penghuni(&k.owner, k.organisasi, p, "081200000002")
            .await;
    let path = format!("{}/pemakaian", k.pangkal);
    for (sesi, fitur, detik) in [
        (&k.owner, "bangunan_3d", None),
        (&k.owner, "bangunan_3d", None),
        (&k.owner, "daftar_kamar", Some(50)),
        (&k.owner, "catat_pembayaran", Some(10)),
        (&k.owner, "catat_pembayaran", Some(99_999)),
        (&penghuni, "bangunan_3d", None),
    ] {
        let isi = json!({"fitur": fitur, "detik": detik});
        k.u.kirim(sesi, "POST", &path, isi).await.harus(204);
    }
    k.u.kirim(&k.owner, "POST", &path, json!({"fitur": "lain"}))
        .await
        .harus(400);
    let semua = kos_db::pemakaian::pemakaian(&k.u.pool)
        .await
        .expect("pemakaian");
    let [p] = semua.as_slice() else {
        panic!("satu kos")
    };
    assert_eq!(
        (p.bangunan_3d, p.daftar_kamar, p.kamar_3d_penghuni),
        (2, 1, 1)
    );
    assert_eq!((p.pembayaran, p.detik_pembayaran), (2, Some(305)));
    assert_eq!(
        (p.penghuni, p.penghuni_berakun, p.penghuni_aktif),
        (1, 1, 1)
    );
}
