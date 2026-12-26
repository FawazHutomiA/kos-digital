//! Pekerjaan latar belakang. Antrean disimpan di PostgreSQL lewat Apalis,
//! dalam skema `apalis` yang terpisah dari tabel aplikasi.

use apalis::prelude::*;
use apalis_postgres::PostgresStorage;
use jiff::Timestamp;
use kos_db::layanan;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pekerjaan {
    /// Membuktikan antrean berfungsi. Dikirim setiap worker mulai.
    PeriksaAntrean,
}

pub async fn kerjakan(tugas: Pekerjaan, pool: Data<PgPool>) -> Result<(), BoxDynError> {
    match tugas {
        Pekerjaan::PeriksaAntrean => {
            layanan::catat_detak(&pool, layanan::ANTREAN, Timestamp::now()).await?;
            tracing::info!("antrean berfungsi");
        }
    }
    Ok(())
}

pub async fn siapkan_antrean(pool: &PgPool) -> anyhow::Result<PostgresStorage<Pekerjaan>> {
    PostgresStorage::setup(pool).await?;
    Ok(PostgresStorage::new(pool))
}
