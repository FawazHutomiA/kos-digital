use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use jiff::Timestamp;
use kos_api::{Aplikasi, aplikasi};
use kos_berkas::Gudang;
use kos_db::{MIGRASI, layanan};
use kos_kabar::Pengirim;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const RAHASIA: &str = "rahasia-untuk-uji";

async fn minta(pool: &PgPool, metode: Method, path: &str) -> (StatusCode, Value) {
    minta_dengan(pool, metode, path, "").await
}

async fn minta_dengan(
    pool: &PgPool,
    metode: Method,
    path: &str,
    izin: &str,
) -> (StatusCode, Value) {
    let permintaan = Request::builder()
        .header("authorization", izin)
        .method(metode)
        .uri(path)
        .body(Body::empty())
        .expect("permintaan sah");
    let respons = aplikasi(Aplikasi {
        ai: None,
        pool: pool.clone(),
        gudang: Gudang::Mati,
        pengirim: Pengirim::dari_lingkungan().expect("pengirim"),
        midtrans: None,
        database: None,
        rahasia_cron: Some(RAHASIA.into()),
    })
    .oneshot(permintaan)
    .await
    .expect("router tidak pernah gagal");
    assert!(respons.headers().contains_key("x-request-id"));
    let status = respons.status();
    let isi = to_bytes(respons.into_body(), 100_000).await.expect("isi");
    (status, serde_json::from_slice(&isi).unwrap_or(Value::Null))
}

#[sqlx::test(migrator = "MIGRASI")]
async fn status_membaca_detak_dari_database(pool: PgPool) -> sqlx::Result<()> {
    let (kode, isi) = minta(&pool, Method::GET, "/api/v1/status").await;
    assert_eq!(kode, StatusCode::OK);
    assert_eq!(isi["layanan"][0]["kondisi"], "belum_pernah");
    assert_eq!(isi["layanan"][0]["terakhir"], Value::Null);

    layanan::catat_detak(&pool, layanan::JADWAL_HARIAN, Timestamp::now()).await?;
    let (_, isi) = minta(&pool, Method::GET, "/api/v1/status").await;
    assert_eq!(isi["layanan"][0]["kondisi"], "berjalan");
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kesalahan_punya_bentuk_tetap(pool: PgPool) {
    let (kode, isi) = minta(&pool, Method::GET, "/api/v1/tidak-ada").await;
    assert_eq!(kode, StatusCode::NOT_FOUND);
    assert_eq!(isi["kode"], "tidak_ditemukan");

    let (kode, isi) = minta(&pool, Method::POST, "/api/v1/status").await;
    assert_eq!(kode, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(isi["kode"], "metode_salah");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn database_mati_tidak_membocorkan_penyebab(pool: PgPool) {
    pool.close().await;
    let (kode, isi) = minta(&pool, Method::GET, "/api/v1/status").await;
    assert_eq!(kode, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        isi,
        json!({
            "kode": "layanan_terganggu",
            "pesan": "Layanan sedang terganggu. Coba lagi sebentar lagi.",
        })
    );

    let (kode, _) = minta(&pool, Method::GET, "/api/v1/hidup").await;
    assert_eq!(kode, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn jadwal_harian_hanya_untuk_yang_punya_kata_kunci(pool: PgPool) {
    kos_worker::siapkan_antrean(&pool)
        .await
        .expect("antrean siap");
    let path = "/api/v1/cron/harian";
    for izin in ["", "Bearer ", "Bearer salah", RAHASIA] {
        let (kode, _) = minta_dengan(&pool, Method::GET, path, izin).await;
        assert_eq!(kode, StatusCode::NOT_FOUND, "izin: {izin:?}");
    }
    let (_, isi) = minta(&pool, Method::GET, "/api/v1/status").await;
    assert_eq!(isi["layanan"][0]["kondisi"], "belum_pernah");

    // Vercel boleh memanggil jadwal yang sama lebih dari sekali.
    for _ in 0..2 {
        let izin = format!("Bearer {RAHASIA}");
        let (kode, _) = minta_dengan(&pool, Method::GET, path, &izin).await;
        assert_eq!(kode, StatusCode::NO_CONTENT);
    }
    let (_, isi) = minta(&pool, Method::GET, "/api/v1/status").await;
    assert_eq!(isi["layanan"][0]["kondisi"], "berjalan");
}
