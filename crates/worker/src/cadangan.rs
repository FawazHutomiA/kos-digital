//! Cadangan harian seluruh database, terpisah dari Neon.
//!
//! Berkasnya disimpan di penyimpanan privat, satu untuk setiap hari, dan dihapus
//! setelah 30 hari. Pemulihannya diuji di `tests/cadangan.rs`.

use std::{path::Path, process::Stdio, time::Duration};

use anyhow::{Context, bail, ensure};
use jiff::{Timestamp, ToSpan, civil::Date, tz::Offset};
use kos_db::layanan;
use sqlx::PgPool;
use tokio::process::Command;

use crate::Lingkungan;

const SIMPAN_HARI: i64 = 30;
/// Berkas `pg_dump` bentuk khusus selalu diawali ini.
const TANDA: &[u8] = b"PGDMP";

pub fn letak_cadangan(tanggal: Date) -> String {
    format!("cadangan/{tanggal}.dump")
}

pub async fn cadangkan(l: &Lingkungan, kini: Timestamp) -> anyhow::Result<()> {
    let url = l.database.as_deref().context("alamat database kosong")?;
    // Pencadangan butuh satu sesi utuh, sama seperti migrasi.
    let url = kos_db::alamat_langsung(url);
    let isi =
        jalankan(Command::new("pg_dump").args(["--format=custom", "--no-owner", "--dbname", &url]))
            .await?;
    ensure!(isi.starts_with(TANDA), "hasil pg_dump tidak dikenali");
    let hari_ini = Offset::constant(7).to_datetime(kini).date();
    let ukuran = isi.len();
    l.gudang
        .simpan(&letak_cadangan(hari_ini), "application/octet-stream", isi)
        .await?;
    // Beberapa hari sekaligus, supaya hari yang terlewat ikut terhapus.
    let lama: Vec<String> = (SIMPAN_HARI..SIMPAN_HARI + 7)
        .map(|n| letak_cadangan(hari_ini.saturating_sub(n.days())))
        .collect();
    l.gudang.hapus(&lama).await?;
    layanan::catat_detak(&l.pool, layanan::CADANGAN, kini).await?;
    tracing::info!(ukuran, "database dicadangkan");
    Ok(())
}

/// Pulihkan satu berkas cadangan ke database yang masih kosong.
pub async fn pulihkan(berkas: &Path, url: &str) -> anyhow::Result<()> {
    let url = kos_db::alamat_langsung(url);
    let pool = kos_db::sambung(&url)?;
    let hasil = siapkan(&pool).await;
    pool.close().await;
    hasil?;
    jalankan(
        Command::new("pg_restore")
            .args([
                "--no-owner",
                "--single-transaction",
                "--exit-on-error",
                "--dbname",
                &url,
            ])
            .arg(berkas),
    )
    .await?;
    Ok(())
}

/// Peran database tidak ikut di dalam cadangan, jadi dibuat lebih dulu.
async fn siapkan(pool: &PgPool) -> anyhow::Result<()> {
    if kos_db::ada_tabel(pool).await? {
        bail!("database tujuan tidak kosong, jadi tidak disentuh");
    }
    kos_db::siapkan_peran(pool).await?;
    Ok(())
}

/// Isi keluaran perintahnya. Alamat database tidak pernah ikut di pesan galat.
async fn jalankan(perintah: &mut Command) -> anyhow::Result<Vec<u8>> {
    let nama = perintah
        .as_std()
        .get_program()
        .to_string_lossy()
        .into_owned();
    let anak = perintah
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("{nama} tidak bisa dijalankan"))?;
    let hasil = tokio::time::timeout(Duration::from_secs(300), anak.wait_with_output())
        .await
        .with_context(|| format!("{nama} terlalu lama"))??;
    if !hasil.status.success() {
        let sebab: String = String::from_utf8_lossy(&hasil.stderr)
            .chars()
            .take(500)
            .collect();
        bail!("{nama} gagal: {sebab}");
    }
    Ok(hasil.stdout)
}
