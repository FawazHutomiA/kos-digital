use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use jiff::Timestamp;
use kos_api::{Aplikasi, aplikasi};
use kos_db::{MIGRASI, layanan};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn minta(pool: &PgPool, metode: Method, path: &str) -> (StatusCode, Value) {
    let permintaan = Request::builder()
        .method(metode)
        .uri(path)
        .body(Body::empty())
        .expect("permintaan sah");
    let respons = aplikasi(Aplikasi { pool: pool.clone() })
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

    layanan::catat_detak(&pool, layanan::WORKER, Timestamp::now()).await?;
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
