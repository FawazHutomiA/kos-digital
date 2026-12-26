use anyhow::Context;
use apalis::prelude::*;
use jiff::Timestamp;
use kos_db::layanan;
use kos_domain::layanan::JEDA_DETAK;
use kos_worker::{Pekerjaan, kerjakan, siapkan_antrean};
use sqlx::PgPool;
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let url = std::env::var("DATABASE_URL")
        .context("variabel DATABASE_URL belum diisi, lihat .env.example")?;
    let pool = kos_db::sambung(&url).await?;
    let mut antrean = siapkan_antrean(&pool).await?;
    antrean.push(Pekerjaan::PeriksaAntrean).await?;

    let mut term = signal(SignalKind::terminate())?;
    let pekerja = WorkerBuilder::new(format!("kos-worker-{}", std::process::id()))
        .backend(antrean)
        .data(pool.clone())
        .build(kerjakan)
        .run_until(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            Ok::<_, std::io::Error>(())
        });

    tracing::info!("worker siap");
    tokio::select! {
        hasil = pekerja => hasil?,
        () = kirim_detak(pool.clone()) => {}
    }
    pool.close().await;
    Ok(())
}

async fn kirim_detak(pool: PgPool) {
    let mut jeda = tokio::time::interval(JEDA_DETAK.unsigned_abs());
    loop {
        jeda.tick().await;
        // Database yang terputus sebentar tidak boleh mematikan worker.
        if let Err(sebab) = layanan::catat_detak(&pool, layanan::WORKER, Timestamp::now()).await {
            tracing::warn!(%sebab, "detak gagal dicatat");
        }
    }
}
