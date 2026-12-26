//! Pekerjaan latar belakang. Antrean disimpan di PostgreSQL lewat Apalis,
//! dalam skema `apalis` yang terpisah dari tabel aplikasi.
//!
//! Tidak ada proses yang menyala terus. API memanggil [`harian`] saat jadwal
//! tiba, lalu antrean dikerjakan sampai habis.

use std::time::Duration;

use anyhow::bail;
use apalis::prelude::*;
use apalis_postgres::PostgresStorage;
use jiff::Timestamp;
use kos_db::{akun, antrean, layanan};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// Di bawah batas waktu fungsi Vercel. Sisa pekerjaan tetap aman di antrean.
const BATAS_KERJA: Duration = Duration::from_secs(50);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pekerjaan {
    /// Membuktikan antrean berfungsi. Dikirim setiap jadwal harian.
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

/// Membuat tabel antrean. Hanya dipanggil oleh perintah migrasi dan uji.
pub async fn siapkan_antrean(pool: &PgPool) -> anyhow::Result<PostgresStorage<Pekerjaan>> {
    PostgresStorage::setup(pool).await?;
    Ok(PostgresStorage::new(pool))
}

/// Pekerjaan sekali sehari. Detak hanya dicatat bila antrean benar-benar habis,
/// sehingga halaman status menunjukkan jadwal yang gagal.
pub async fn harian(pool: &PgPool) -> anyhow::Result<()> {
    akun::bersihkan(pool).await?;
    let mut penyimpanan = PostgresStorage::new(pool);
    penyimpanan.push(Pekerjaan::PeriksaAntrean).await?;

    let nama = format!("harian-{}", Timestamp::now().as_nanosecond());
    WorkerBuilder::new(nama)
        .backend(penyimpanan)
        .data(pool.clone())
        .build(kerjakan)
        .run_until(sampai_habis(pool.clone()))
        .await?;

    let tersisa = antrean::tersisa(pool).await?;
    if tersisa > 0 {
        bail!("{tersisa} pekerjaan belum selesai");
    }
    layanan::catat_detak(pool, layanan::JADWAL_HARIAN, Timestamp::now()).await?;
    Ok(())
}

async fn sampai_habis(pool: PgPool) -> std::io::Result<()> {
    let tunggu = async {
        while !matches!(antrean::tersisa(&pool).await, Ok(0)) {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    };
    // Waktu habis bukan kegagalan di sini. Pemanggil yang memeriksa sisanya.
    tokio::time::timeout(BATAS_KERJA, tunggu).await.ok();
    Ok(())
}
