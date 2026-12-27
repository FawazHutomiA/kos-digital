//! Cadangan hanya berguna bila bisa dipulihkan. Uji ini mencadangkan database
//! berisi data sungguhan dari API, memulihkannya ke database kosong, lalu
//! membuka datanya lewat API yang sama.

mod bantu;

use bantu::{PNG, Uji};
use jiff::Timestamp;
use kos_db::{MIGRASI, layanan};
use kos_worker::{Lingkungan, cadangkan, harian, letak_cadangan, pulihkan, siapkan_antrean};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Alamat server yang sama dengan nama database lain.
fn alamat(server: &str, database: &str) -> String {
    let (pangkal, _) = server.rsplit_once('/').expect("alamat lengkap");
    format!("{pangkal}/{database}")
}

/// Semua tabel beserta jumlah barisnya.
async fn isi(pool: &PgPool) -> sqlx::Result<Vec<(String, i64)>> {
    let tabel: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables
         WHERE schemaname NOT IN ('pg_catalog', 'information_schema') ORDER BY 1",
    )
    .fetch_all(pool)
    .await?;
    let mut hasil = Vec::new();
    for t in tabel {
        let n = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}")))
            .fetch_one(pool)
            .await?;
        hasil.push((t, n));
    }
    Ok(hasil)
}

#[sqlx::test(migrator = "MIGRASI")]
async fn cadangan_bisa_dipulihkan_ke_server_kosong(pool: PgPool) -> sqlx::Result<()> {
    siapkan_antrean(&pool).await.expect("antrean");
    let u = Uji::baru(pool.clone());
    let (owner, organisasi) = u.owner("a@kos.id", "Kos A").await;
    let properti = u.properti(&owner, organisasi, "Melati").await;
    let kontrak = u.kontrak(&owner, organisasi, properti).await;
    let path = format!("/organisasi/{organisasi}/kontrak/{kontrak}");
    let bukti = u.unggah(&owner, &format!("{path}/berkas"), PNG).await;
    let bayar = json!({
        "kunci": Uuid::new_v4(), "jumlah": 1_000_000, "tanggal": "2026-02-01",
        "metode": "transfer", "berkas": bukti.harus(201).isi["id"],
    });
    u.kirim(&owner, "POST", &format!("{path}/pembayaran"), bayar)
        .await
        .harus(201);

    let server = std::env::var("DATABASE_URL").expect("alamat server uji");
    let nama = pool
        .connect_options()
        .get_database()
        .expect("nama")
        .to_owned();
    let l = Lingkungan {
        pool: pool.clone(),
        gudang: u.gudang.clone(),
        pengirim: u.pengirim.clone(),
        midtrans: u.midtrans.clone(),
        database: Some(alamat(&server, &nama).into()),
    };
    let kini = Timestamp::now();
    cadangkan(&l, kini).await.expect("dicadangkan");
    assert!(
        layanan::detak_terakhir(&pool, layanan::CADANGAN)
            .await?
            .is_some()
    );

    // CI memakai server kedua yang belum pernah dimigrasi. Di tempat lain cukup
    // database baru di server yang sama.
    let server_kosong = std::env::var("DATABASE_URL_KOSONG").unwrap_or(server);
    let tujuan = format!("pulih_{}", Uuid::new_v4().simple());
    let admin = PgPool::connect(&server_kosong).await?;
    let buat = format!("CREATE DATABASE {tujuan} TEMPLATE template0");
    sqlx::query(sqlx::AssertSqlSafe(buat))
        .execute(&admin)
        .await?;
    let url = alamat(&server_kosong, &tujuan);

    let tanggal = jiff::tz::Offset::constant(7).to_datetime(kini).date();
    let isi_cadangan = u
        .gudang
        .baca(&letak_cadangan(tanggal))
        .await
        .expect("terbaca")
        .expect("cadangan hari ini ada");
    let berkas = std::env::temp_dir().join(format!("{tujuan}.dump"));
    std::fs::write(&berkas, isi_cadangan).expect("tersalin");
    pulihkan(&berkas, &url).await.expect("dipulihkan");

    let pulih = PgPool::connect(&url).await?;
    let mut harap = isi(&pool).await?;
    // Detak pencadangan dicatat setelah cadangannya selesai dibuat.
    for (t, n) in &mut harap {
        if t == "public.detak_layanan" {
            *n -= 1;
        }
    }
    assert_eq!(isi(&pulih).await?, harap);

    // Kata sandi, sesi, hak akses per baris, dan hitungan uangnya masih sama.
    let baru = Uji::baru(pulih.clone());
    let tagihan = format!("{path}/tagihan");
    let asli = u.get(&owner, &tagihan).await.harus(200).isi;
    assert_eq!(asli["pembayaran"][0]["kuitansi"], "KW-00001");
    assert_eq!(baru.get(&owner, &tagihan).await.harus(200).isi, asli);
    baru.masuk("a@kos.id", bantu::SANDI).await.harus(204);
    let (_, lain) = baru.owner("b@kos.id", "Kos B").await;
    let asing = format!("/organisasi/{lain}/kontrak/{kontrak}");
    baru.kirim(&owner, "GET", &asing, Value::Null)
        .await
        .harus(404);

    // Database yang sudah berisi tidak pernah ditimpa.
    let galat = pulihkan(&berkas, &url).await.expect_err("tidak kosong");
    assert!(galat.to_string().contains("tidak kosong"));

    // Pekerjaan harian yang lengkap langsung berjalan di database hasil pemulihan.
    assert_eq!(
        layanan::detak_terakhir(&pulih, layanan::CADANGAN).await?,
        None
    );
    let l = Lingkungan {
        pool: pulih.clone(),
        gudang: u.gudang.clone(),
        pengirim: u.pengirim.clone(),
        midtrans: u.midtrans.clone(),
        database: Some(url.into()),
    };
    harian(&l).await.expect("pekerjaan harian selesai");
    for nama in [layanan::CADANGAN, layanan::ANTREAN, layanan::JADWAL_HARIAN] {
        let terakhir = layanan::detak_terakhir(&pulih, nama).await?;
        assert!(terakhir.is_some(), "{nama}");
    }

    pulih.close().await;
    drop(baru);
    let hapus = format!("DROP DATABASE {tujuan} WITH (FORCE)");
    sqlx::query(sqlx::AssertSqlSafe(hapus))
        .execute(&admin)
        .await?;
    std::fs::remove_file(berkas).ok();
    Ok(())
}
