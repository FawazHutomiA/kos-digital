use anyhow::{Context, bail};
use kos_api::{Aplikasi, aplikasi, openapi};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    match std::env::args().nth(1).as_deref() {
        None | Some("jalan") => jalan().await,
        Some("migrasi") => migrasi().await,
        Some("openapi") => {
            println!("{}", openapi().to_pretty_json()?);
            Ok(())
        }
        Some(lain) => bail!("perintah tidak dikenal: {lain}. Pilihan: jalan, migrasi, openapi"),
    }
}

fn env(nama: &str) -> anyhow::Result<String> {
    std::env::var(nama).with_context(|| format!("variabel {nama} belum diisi, lihat .env.example"))
}

async fn migrasi() -> anyhow::Result<()> {
    let pool = kos_db::sambung(&env("DATABASE_URL")?).await?;
    kos_db::MIGRASI.run(&pool).await?;
    println!("Migrasi database selesai.");
    Ok(())
}

async fn jalan() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let pool = kos_db::sambung(&env("DATABASE_URL")?).await?;
    let pendengar = TcpListener::bind(env("ALAMAT_API")?).await?;
    tracing::info!(alamat = %pendengar.local_addr()?, "API siap");
    axum::serve(pendengar, aplikasi(Aplikasi { pool: pool.clone() }))
        .with_graceful_shutdown(berhenti())
        .await?;
    pool.close().await;
    Ok(())
}

/// Selesai saat Ctrl+C atau SIGTERM dari server.
async fn berhenti() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        Err(_) => {
            tokio::signal::ctrl_c().await.ok();
        }
    }
}
