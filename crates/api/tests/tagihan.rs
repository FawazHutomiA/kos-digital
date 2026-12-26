//! Tagihan dan pembayaran, termasuk semua yang tidak boleh terjadi pada uang.

mod bantu;

use bantu::{Jawaban, PNG, Uji, id, kontrak};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::{MIGRASI, ruang::Ruang, tagihan::terbitkan_properti};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Properti ujinya di zona WIB.
fn hari(geser: i64) -> Date {
    let ini = Offset::constant(7).to_datetime(Timestamp::now()).date();
    ini.saturating_add(geser.days())
}

fn teks(geser: i64) -> String {
    hari(geser).to_string()
}

/// Satu kos dengan satu penghuni yang masuk sepuluh hari lalu. Sewanya
/// Rp1.000.000, belum dibayar, dan dendanya sudah tujuh hari.
struct Kos {
    u: Uji,
    owner: String,
    organisasi: Uuid,
    properti: Uuid,
    kamar: Vec<Uuid>,
    kontrak: Uuid,
}

const TAGIHAN: i64 = 1_070_000;

impl Kos {
    async fn baru(pool: PgPool) -> Self {
        let u = Uji::baru(pool);
        let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
        let path = format!("/organisasi/{organisasi}/properti");
        let jawaban = u.kirim(&owner, "POST", &path, bantu::panduan("Melati", 1, 2));
        let properti = id(&jawaban.await.harus(201).isi["id"]);
        let b = u
            .get(&owner, &format!("{path}/{properti}"))
            .await
            .harus(200);
        let kamar: Vec<Uuid> = b.isi["kamar"]
            .as_array()
            .expect("daftar kamar")
            .iter()
            .map(|k| id(&k["id"]))
            .collect();
        let mut k = Self {
            u,
            owner,
            organisasi,
            properti,
            kamar,
            kontrak: Uuid::nil(),
        };
        k.kontrak = k.masuk(kontrak(k.kamar[0], &teks(-10))).await;
        k
    }

    async fn dari(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> Jawaban {
        let path = format!("/organisasi/{}{path}", self.organisasi);
        self.u.kirim(sesi, metode, &path, isi).await
    }

    async fn kirim(&self, metode: &str, path: &str, isi: Value) -> Jawaban {
        self.dari(&self.owner, metode, path, isi).await
    }

    async fn masuk(&self, isi: Value) -> Uuid {
        id(&self.kirim("POST", "/kontrak", isi).await.harus(201).isi["id"])
    }

    async fn buku_dari(&self, sesi: &str) -> Value {
        let path = format!("/kontrak/{}/tagihan", self.kontrak);
        self.dari(sesi, "GET", &path, Value::Null)
            .await
            .harus(200)
            .isi
    }

    async fn buku(&self) -> Value {
        self.buku_dari(&self.owner).await
    }

    async fn bayar(&self, sesi: &str, isi: Value) -> Jawaban {
        let path = format!("/kontrak/{}/pembayaran", self.kontrak);
        self.dari(sesi, "POST", &path, isi).await
    }

    async fn putuskan(&self, pembayaran: Uuid, apa: &str, isi: Value) -> Jawaban {
        self.kirim("POST", &format!("/pembayaran/{pembayaran}/{apa}"), isi)
            .await
    }

    /// Warna kamar pertama di bangunan 3D.
    async fn warna(&self) -> Value {
        let path = format!("/properti/{}", self.properti);
        let b = self.kirim("GET", &path, Value::Null).await.harus(200).isi;
        b["kamar"][0]["pembayaran"].clone()
    }

    async fn penjaga(&self) -> String {
        let token = self
            .u
            .undang(&self.owner, self.organisasi, "penjaga", &[self.properti])
            .await;
        let masuk = self.u.terima(&token, "081200000001").await.harus(204);
        masuk.cookie.expect("masuk")
    }

    async fn penghuni(&self, kontrak: Uuid, hp: &str) -> String {
        let token = self
            .u
            .undang_penghuni(&self.owner, self.organisasi, kontrak)
            .await;
        let masuk = self.u.terima(&token, hp).await.harus(204);
        masuk.cookie.expect("masuk")
    }

    async fn unggah(&self, sesi: &str, isi: &[u8]) -> Jawaban {
        let path = format!(
            "/organisasi/{}/kontrak/{}/berkas",
            self.organisasi, self.kontrak
        );
        self.u.unggah(sesi, &path, isi).await
    }
}

fn tunai(jumlah: i64) -> Value {
    json!({
        "kunci": Uuid::new_v4(), "jumlah": jumlah, "tanggal": teks(0), "metode": "tunai", "berkas": null,
    })
}

fn dengan(mut isi: Value, ubah: &[(&str, Value)]) -> Value {
    for (kolom, nilai) in ubah {
        isi[*kolom] = nilai.clone();
    }
    isi
}

#[track_caller]
fn salah(jawaban: Jawaban, kolom: &str) {
    let jawaban = jawaban.harus(422);
    assert_eq!(jawaban.isi["kolom"], kolom, "{jawaban:?}");
}

fn status(buku: &Value) -> Vec<&str> {
    let tagihan = buku["tagihan"].as_array().expect("daftar tagihan");
    tagihan
        .iter()
        .map(|t| t["status"].as_str().expect("status"))
        .collect()
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pekerjaan_tagihan_dua_kali_tidak_menggandakan(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    let awal = k.buku().await;
    assert_eq!(status(&awal), ["mendatang", "menunggak"]);
    assert_eq!(awal["tagihan"][1]["dari"], teks(-10));
    assert_eq!(awal["tagihan"][1]["denda"], 70_000);
    assert_eq!(awal["tunggakan"], TAGIHAN);

    let jalan = || terbitkan_properti(&k.u.pool, k.organisasi, k.properti, Timestamp::now());
    let bersamaan = tokio::join!(jalan(), jalan(), jalan());
    assert_eq!((bersamaan.0?, bersamaan.1?, bersamaan.2?), (0, 0, 0));
    assert_eq!(k.buku().await, awal);

    // Sebulan kemudian terbit tepat satu, walaupun pekerjaannya bersamaan.
    let nanti = Timestamp::now().saturating_add(jiff::SignedDuration::from_hours(24 * 25));
    let nanti = nanti.expect("waktu sah");
    let jalan = || terbitkan_properti(&k.u.pool, k.organisasi, k.properti, nanti);
    let bersamaan = tokio::join!(jalan(), jalan(), jalan());
    assert_eq!(bersamaan.0? + bersamaan.1? + bersamaan.2?, 1);
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn tombol_bayar_dua_kali_hanya_satu_pembayaran(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    let isi = tunai(TAGIHAN);
    let kirim = || k.bayar(&k.owner, isi.clone());
    let hasil = tokio::join!(kirim(), kirim(), kirim(), kirim());
    let semua = [hasil.0, hasil.1, hasil.2, hasil.3].map(|j| id(&j.harus(201).isi["id"]));
    assert!(semua.iter().all(|s| *s == semua[0]));
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM pembayaran")
        .fetch_one(&k.u.pool)
        .await?;
    assert_eq!(jumlah, 1);

    // Kunci yang sama untuk isi yang berbeda berarti ada yang salah.
    k.bayar(&k.owner, dengan(isi, &[("jumlah", json!(5))]))
        .await
        .harus(409);

    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "lunas"]);
    assert_eq!(buku["pembayaran"][0]["kuitansi"], "KW-00001");
    assert_eq!(k.warna().await, "lunas");
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn setoran_penjaga_menunggu_pengesahan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let penjaga = k.penjaga().await;
    let transfer = dengan(tunai(TAGIHAN), &[("metode", json!("transfer"))]);
    salah(k.bayar(&penjaga, transfer).await, "metode");
    let jawaban = k.bayar(&penjaga, tunai(TAGIHAN)).await.harus(201);
    let setoran = id(&jawaban.isi["id"]);

    // Belum disahkan, jadi tidak ada yang berubah.
    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "menunggak"]);
    assert_eq!(buku["tunggakan"], TAGIHAN);
    assert_eq!(buku["pembayaran"][0]["status"], "menunggu");
    assert_eq!(buku["pembayaran"][0]["kuitansi"], Value::Null);
    assert_eq!(k.warna().await, "menunggak");
    let kuitansi = format!("/organisasi/{}/pembayaran/{setoran}/kuitansi", k.organisasi);
    assert_eq!(k.u.unduh(&k.owner, &kuitansi).await.0, 409);

    // Penjaga tidak melihat nominal, kecuali yang ia catat sendiri.
    let lihat = k.buku_dari(&penjaga).await;
    assert_eq!(lihat["status"], "menunggak");
    for kolom in ["tunggakan", "sisa", "saldo"] {
        assert_eq!(lihat[kolom], Value::Null);
    }
    assert_eq!(lihat["tagihan"][1]["jumlah"], Value::Null);
    assert_eq!(lihat["tagihan"][1]["denda"], Value::Null);
    assert_eq!(lihat["pembayaran"][0]["jumlah"], TAGIHAN);

    let sahkan = || k.putuskan(setoran, "sahkan", Value::Null);
    let dua = tokio::join!(sahkan(), sahkan());
    dua.0.harus(204);
    dua.1.harus(204);
    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "lunas"]);
    assert_eq!(buku["pembayaran"][0]["kuitansi"], "KW-00001");
    assert_eq!(k.warna().await, "lunas");
    // Yang sudah sah tidak bisa ditarik penjaga.
    let path = format!("/pembayaran/{setoran}/batalkan");
    let tarik = k.dari(&penjaga, "POST", &path, json!({"alasan": null}));
    tarik.await.harus(409);

    // Pembayaran yang dicatat orang lain tertutup bagi penjaga ini.
    let lain = k.bayar(&k.owner, tunai(5_000)).await.harus(201);
    let lain = id(&lain.isi["id"]);
    let path = format!("/organisasi/{}/pembayaran/{lain}/kuitansi", k.organisasi);
    assert_eq!(k.u.unduh(&penjaga, &path).await.0, 403);
    let daftar = k.dari(&penjaga, "GET", "/pembayaran", Value::Null).await;
    assert_eq!(daftar.harus(200).isi[0]["jumlah"], Value::Null);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn ajuan_bisa_ditolak_atau_ditarik(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let penjaga = k.penjaga().await;
    let satu = id(&k.bayar(&penjaga, tunai(1_000)).await.harus(201).isi["id"]);
    let dua = id(&k.bayar(&penjaga, tunai(2_000)).await.harus(201).isi["id"]);
    let tanpa = k.putuskan(satu, "batalkan", json!({"alasan": null}));
    salah(tanpa.await, "alasan");
    let alasan = json!({"alasan": "Uangnya kurang"});
    k.putuskan(satu, "batalkan", alasan.clone())
        .await
        .harus(204);
    k.putuskan(satu, "batalkan", alasan).await.harus(409);
    k.putuskan(satu, "sahkan", Value::Null).await.harus(409);
    let path = format!("/pembayaran/{dua}/batalkan");
    let tarik = k.dari(&penjaga, "POST", &path, json!({"alasan": null}));
    tarik.await.harus(204);
    let buku = k.buku().await;
    assert_eq!(buku["pembayaran"][0]["status"], "batal");
    assert_eq!(buku["pembayaran"][1]["status"], "ditolak");
    assert_eq!(buku["pembayaran"][1]["alasan"], "Uangnya kurang");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn cicilan_pembatalan_dan_kuitansi(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let bayar = async |jumlah| id(&k.bayar(&k.owner, tunai(jumlah)).await.harus(201).isi["id"]);
    bayar(400_000).await;
    let buku = k.buku().await;
    assert_eq!(buku["tagihan"][1]["terbayar"], 400_000);
    assert_eq!(buku["tunggakan"], TAGIHAN - 400_000);
    let kedua = bayar(TAGIHAN - 400_000).await;
    assert_eq!(k.buku().await["tunggakan"], 0);

    let path = format!("/organisasi/{}/pembayaran/{kedua}/kuitansi", k.organisasi);
    let memuat = |isi: &[u8], teks: &str| isi.windows(teks.len()).any(|w| w == teks.as_bytes());
    let (kode, jenis, isi) = k.u.unduh(&k.owner, &path).await;
    assert_eq!((kode, jenis.as_str()), (200, "application/pdf"));
    for t in [
        "KW-00002",
        "Sari",
        "Kos A",
        "Melati",
        "kamar 101",
        "Rp670.000",
    ] {
        assert!(memuat(&isi, t), "{t}");
    }

    salah(
        k.putuskan(kedua, "batalkan", json!({"alasan": " "})).await,
        "alasan",
    );
    let alasan = json!({"alasan": "Salah catat"});
    k.putuskan(kedua, "batalkan", alasan).await.harus(204);
    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "menunggak"]);
    assert_eq!(buku["tunggakan"], TAGIHAN - 400_000);
    let (_, _, isi) = k.u.unduh(&k.owner, &path).await;
    assert!(memuat(&isi, "DIBATALKAN"));
    // Nomor yang batal tidak dipakai ulang.
    bayar(1_000).await;
    assert_eq!(k.buku().await["pembayaran"][0]["kuitansi"], "KW-00003");

    // Lebih bayar menutup bulan berikutnya, dan tagihan baru menyusul.
    bayar(TAGIHAN - 401_000 + 1_000_000).await;
    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "lunas", "lunas"]);
    assert_eq!(buku["saldo"], 0);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pembayaran_tidak_bisa_diubah_lewat_aplikasi(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    k.bayar(&k.owner, tunai(1_000)).await.harus(201);
    for perintah in [
        "UPDATE pembayaran SET jumlah = 1",
        "UPDATE pembayaran SET tanggal = '2026-01-01'",
        "DELETE FROM pembayaran",
        "UPDATE tagihan SET jumlah = 1",
        "DELETE FROM urutan_kuitansi",
    ] {
        let mut ruang = Ruang::mulai(&k.u.pool, k.organisasi, Uuid::nil()).await?;
        let galat = sqlx::query(perintah).execute(ruang.koneksi()).await;
        let galat = galat.expect_err(perintah).to_string();
        assert!(galat.contains("permission denied"), "{galat}");
    }
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn isian_pembayaran_diperiksa(pool: PgPool) {
    let k = Kos::baru(pool).await;
    for (kolom, nilai) in [
        ("jumlah", json!(0)),
        ("jumlah", json!(-5)),
        ("jumlah", json!(1_000_000_001)),
        ("tanggal", json!(teks(1))),
        ("tanggal", json!(teks(-71))),
        ("berkas", json!(Uuid::new_v4())),
    ] {
        let isi = dengan(tunai(1_000), &[(kolom, nilai)]);
        salah(k.bayar(&k.owner, isi).await, kolom);
    }
    // Uang muka sebelum masuk boleh dicatat.
    let isi = dengan(tunai(1_000), &[("tanggal", json!(teks(-70)))]);
    k.bayar(&k.owner, isi).await.harus(201);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penghuni_mengirim_bukti_transfer(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let sari = k.penghuni(k.kontrak, "081200000002").await;
    let lain = k.masuk(kontrak(k.kamar[1], &teks(-1))).await;
    let budi = k.penghuni(lain, "081200000003").await;

    salah(k.unggah(&sari, b"<html>").await, "berkas");
    salah(
        k.unggah(&sari, &vec![0xff; 4 * 1024 * 1024 + 1]).await,
        "berkas",
    );
    k.unggah(&budi, PNG).await.harus(404);
    let besar = [PNG, &vec![0; 3 * 1024 * 1024]].concat();
    let berkas = id(&k.unggah(&sari, &besar).await.harus(201).isi["id"]);

    let transfer = dengan(tunai(TAGIHAN), &[("metode", json!("transfer"))]);
    salah(k.bayar(&sari, tunai(TAGIHAN)).await, "metode");
    salah(k.bayar(&sari, transfer.clone()).await, "berkas");
    k.bayar(&budi, transfer.clone()).await.harus(404);
    let isi = dengan(transfer, &[("berkas", json!(berkas))]);
    // Berkas milik penghuni tidak bisa dipakai orang lain.
    let pinjam = dengan(isi.clone(), &[("kunci", json!(Uuid::new_v4()))]);
    salah(k.bayar(&k.owner, pinjam).await, "berkas");
    let bayar = id(&k.bayar(&sari, isi.clone()).await.harus(201).isi["id"]);
    // Satu bukti hanya untuk satu pembayaran.
    let lagi = dengan(isi, &[("kunci", json!(Uuid::new_v4()))]);
    salah(k.bayar(&sari, lagi).await, "berkas");

    let path = format!("/organisasi/{}/pembayaran/{bayar}/bukti", k.organisasi);
    for sesi in [&k.owner, &sari] {
        let (kode, jenis, _) = k.u.unduh(sesi, &path).await;
        assert_eq!((kode, jenis.as_str()), (200, "image/png"));
    }
    assert_eq!(k.u.unduh(&budi, &path).await.0, 404);

    let buku = k.buku_dari(&sari).await;
    assert_eq!(buku["tunggakan"], TAGIHAN);
    assert_eq!(buku["pembayaran"][0]["ada_bukti"], true);
    k.putuskan(bayar, "sahkan", Value::Null).await.harus(204);
    assert_eq!(k.buku_dari(&sari).await["tunggakan"], 0);
    // Penghuni hanya melihat tagihannya sendiri.
    let daftar = k.dari(&sari, "GET", "/tagihan", Value::Null).await;
    assert_eq!(daftar.harus(200).isi.as_array().map(Vec::len), Some(1));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn ketentuan_baru_tidak_menyentuh_yang_sudah_dibayar(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let path = format!("/kontrak/{}", k.kontrak);
    // Pindah kamar hari ini: yang sudah jatuh tempo tetap, yang mendatang harga baru.
    let isi = json!({"kamar": k.kamar[1], "tanggal": teks(0), "harga": 1_500_000});
    k.kirim("POST", &format!("{path}/pindah"), isi)
        .await
        .harus(204);
    let jumlah = |b: &Value| {
        let t = b["tagihan"].as_array().expect("daftar").iter();
        t.map(|t| t["jumlah"].as_i64().expect("jumlah"))
            .collect::<Vec<_>>()
    };
    assert_eq!(jumlah(&k.buku().await), [1_500_000, 1_000_000]);

    // Yang mendatang dibayar di muka, lalu harganya naik lagi.
    k.bayar(&k.owner, tunai(TAGIHAN + 1_500_000))
        .await
        .harus(201);
    let isi = json!({"sampai": null, "berlaku": teks(0), "harga": 2_000_000, "periode_bulan": 3});
    k.kirim("POST", &format!("{path}/perpanjang"), isi)
        .await
        .harus(204);
    let buku = k.buku().await;
    assert_eq!(jumlah(&buku), [6_000_000, 1_500_000, 1_000_000]);
    assert_eq!(status(&buku)[1..], ["lunas", "lunas"]);

    // Rencana keluar menghapus tagihan setelahnya, dan membatalkannya mengembalikan.
    let rencana = format!("{path}/rencana-keluar");
    k.kirim("PUT", &rencana, json!({"tanggal": teks(1)}))
        .await
        .harus(204);
    assert_eq!(jumlah(&k.buku().await), [1_500_000, 1_000_000]);
    k.kirim("PUT", &rencana, json!({"tanggal": null}))
        .await
        .harus(204);
    assert_eq!(k.buku().await["tagihan"].as_array().map(Vec::len), Some(3));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn aturan_denda_baru_tidak_berlaku_surut(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let path = format!("/properti/{}/aturan-tagihan", k.properti);
    let isi = json!({"tenggang_hari": 0, "denda_per_hari": 50_000, "denda_maks": 900_000, "cara_bayar": " BCA 000 \r\n a.n. Uji "});
    let tolak = dengan(isi.clone(), &[("tenggang_hari", json!(61))]);
    salah(k.kirim("PUT", &path, tolak).await, "tenggang_hari");
    k.kirim("PUT", &path, isi).await.harus(204);
    let buku = k.buku().await;
    assert_eq!(buku["tagihan"][1]["denda"], 70_000);
    assert_eq!(buku["cara_bayar"], "BCA 000 \n a.n. Uji");
    // Disusun ulang karena harganya berubah mundur, tetapi dendanya tetap yang lama.
    let ubah = json!({"sampai": null, "berlaku": teks(-10), "harga": 900_000, "periode_bulan": 1});
    let path = format!("/kontrak/{}/perpanjang", k.kontrak);
    k.kirim("POST", &path, ubah).await.harus(204);
    let buku = k.buku().await;
    assert_eq!(buku["tagihan"][1]["jumlah"], 900_000);
    assert_eq!(buku["tagihan"][1]["denda"], 70_000);
    // Penghuni baru memakai aturan baru.
    let baru = k.masuk(kontrak(k.kamar[1], &teks(-10))).await;
    let path = format!("/kontrak/{baru}/tagihan");
    let b = k.kirim("GET", &path, Value::Null).await;
    assert_eq!(b.harus(200).isi["tagihan"][1]["denda"], 500_000);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn owner_menghapus_denda_dan_membatalkan_tagihan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    let tagihan = id(&k.buku().await["tagihan"][1]["id"]);
    let path = format!("/tagihan/{tagihan}");
    k.kirim("POST", &format!("{path}/hapus-denda"), Value::Null)
        .await
        .harus(204);
    assert_eq!(k.buku().await["tunggakan"], 1_000_000);
    k.bayar(&k.owner, tunai(300_000)).await.harus(201);
    let batal = format!("{path}/batalkan");
    salah(
        k.kirim("POST", &batal, json!({"alasan": ""})).await,
        "alasan",
    );
    let alasan = json!({"alasan": "Bulan pertama gratis"});
    k.kirim("POST", &batal, alasan.clone()).await.harus(204);
    k.kirim("POST", &batal, alasan).await.harus(409);
    let buku = k.buku().await;
    assert_eq!(status(&buku), ["mendatang", "batal"]);
    assert_eq!(buku["tunggakan"], 0);
    // Uangnya pindah ke tagihan berikutnya.
    assert_eq!(buku["tagihan"][0]["terbayar"], 300_000);
}

async fn akhiri(k: &Kos, biaya: i64, potong: bool) {
    let path = format!("/kamar/{}", k.kamar[0]);
    let kamar = k.kirim("GET", &path, Value::Null).await.harus(200).isi;
    let barang: Value = kamar["barang"]
        .as_array()
        .expect("barang")
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let rusak = i == 0 && biaya > 0;
            json!({"barang": b["id"], "kondisi": if rusak { "rusak" } else { "baik" }, "biaya": if rusak { biaya } else { 0 }})
        })
        .collect();
    let isi = json!({"tanggal": teks(0), "pemeriksaan": barang, "potongan": [], "potong_tunggakan": potong});
    k.kirim("POST", &format!("/kontrak/{}/akhiri", k.kontrak), isi)
        .await
        .harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn keluar_memakai_jaminan_untuk_tunggakan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    akhiri(&k, 100_000, true).await;
    let buku = k.buku().await;
    // Jaminan 500.000, dipotong 100.000 untuk barang, sisanya untuk sewa.
    assert_eq!(status(&buku), ["menunggak"]);
    assert_eq!(buku["tunggakan"], TAGIHAN - 400_000);
    assert_eq!(buku["pembayaran"][0]["metode"], "jaminan");
    let path = format!("/kontrak/{}", k.kontrak);
    let r = k.kirim("GET", &path, Value::Null).await.harus(200).isi;
    assert_eq!(r["keluar"]["untuk_tagihan"], 400_000);
    assert_eq!(r["keluar"]["dikembalikan"], 0);
    // Sisanya masih bisa dibayar setelah keluar.
    let daftar = k.kirim("GET", "/tagihan", Value::Null).await.harus(200).isi;
    assert_eq!(daftar[0]["sudah_keluar"], true);
    k.bayar(&k.owner, tunai(TAGIHAN - 400_000)).await.harus(201);
    let daftar = k.kirim("GET", "/tagihan", Value::Null).await.harus(200).isi;
    assert_eq!(daftar, json!([]));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn keluar_dengan_kekurangan_dan_kelebihan(pool: PgPool) {
    let k = Kos::baru(pool).await;
    // Bulan depan sudah dibayar, lalu penghuninya keluar hari ini.
    k.bayar(&k.owner, tunai(TAGIHAN + 1_000_000))
        .await
        .harus(201);
    akhiri(&k, 700_000, true).await;
    let buku = k.buku().await;
    // Yang sudah dibayar untuk bulan depan menutup kekurangan 200.000.
    assert_eq!(status(&buku), ["batal", "lunas", "lunas"]);
    let keluar = buku["tagihan"].as_array().expect("daftar").iter();
    let keluar = keluar.clone().find(|t| t["keluar"] == true).expect("ada");
    assert_eq!(keluar["jumlah"], 200_000);
    assert_eq!(buku["saldo"], 800_000);
    let daftar = k.kirim("GET", "/tagihan", Value::Null).await.harus(200).isi;
    assert_eq!(daftar[0]["saldo"], 800_000);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kontrak_batal_menutup_tagihannya(pool: PgPool) {
    let mut k = Kos::baru(pool).await;
    k.kontrak = k.masuk(kontrak(k.kamar[1], &teks(3))).await;
    assert_eq!(status(&k.buku().await), ["segera"]);
    let path = format!("/kontrak/{}/batalkan", k.kontrak);
    k.kirim("POST", &path, json!({"alasan": "Batal"}))
        .await
        .harus(204);
    assert_eq!(k.buku().await["tagihan"], json!([]));
    k.bayar(&k.owner, tunai(1_000)).await.harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penagihan_dimulai_sesuai_pilihan(pool: PgPool) -> sqlx::Result<()> {
    let k = Kos::baru(pool).await;
    // Sudah tinggal lama. Tanpa pilihan, hanya periode berjalan yang ditagih.
    let lama = kontrak(k.kamar[1], &teks(-400));
    let salah_tanggal = dengan(lama.clone(), &[("tagih_sejak", json!(teks(-401)))]);
    salah(
        k.kirim("POST", "/kontrak", salah_tanggal).await,
        "tagih_sejak",
    );
    let baru = k
        .masuk(dengan(lama, &[("tagih_sejak", json!(teks(1)))]))
        .await;
    let path = format!("/kontrak/{baru}/tagihan");
    let b = k.kirim("GET", &path, Value::Null).await.harus(200).isi;
    assert_eq!(b["tagihan"].as_array().map(Vec::len), Some(1));
    assert_eq!(b["tunggakan"], 0);

    // Kontrak dari sebelum ada tagihan tidak tiba-tiba menunggak.
    sqlx::query("DELETE FROM tagihan")
        .execute(&k.u.pool)
        .await?;
    sqlx::query("UPDATE kontrak SET tagih_sejak = NULL")
        .execute(&k.u.pool)
        .await?;
    assert_eq!(k.warna().await, "lunas");
    let terbit = terbitkan_properti(&k.u.pool, k.organisasi, k.properti, Timestamp::now()).await?;
    assert_eq!(terbit, 2);
    let buku = k.buku().await;
    assert_eq!(buku["tagihan"].as_array().map(Vec::len), Some(1));
    assert_eq!(buku["tunggakan"], 0);
    Ok(())
}
