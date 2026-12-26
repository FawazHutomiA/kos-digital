//! Satu-satunya tempat yang menulis SQL.

pub mod antrean;
pub mod layanan;

use std::time::Duration;

use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions};

pub static MIGRASI: Migrator = sqlx::migrate!();

/// Sambungan baru dibuka saat pertama dipakai, supaya API cepat menyala dan
/// tetap bisa menjelaskan masalahnya bila database tidak terjangkau.
/// Jumlahnya kecil karena setiap instans API punya kumpulan sambungan sendiri.
pub fn sambung(url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(8))
        .connect_lazy(url)
}

/// Migrasi yang belum diterapkan ke database ini.
pub async fn migrasi_tertunda(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let ada: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(pool)
        .await?;
    let selesai: Vec<i64> = if ada {
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success")
            .fetch_all(pool)
            .await?
    } else {
        Vec::new()
    };
    Ok(MIGRASI
        .iter()
        .filter(|m| !selesai.contains(&m.version))
        .map(|m| format!("{} {}", m.version, m.description))
        .collect())
}
