//! Satu-satunya tempat yang menulis SQL.

pub mod ai;
pub mod akun;
pub mod antrean;
pub mod berkas;
pub mod dua_langkah;
pub mod ekspor;
pub mod kontrak;
pub mod kos;
pub mod langganan;
pub mod laporan;
pub mod layanan;
pub mod notifikasi;
pub mod online;
pub mod pemakaian;
pub mod penutupan;
pub mod perawatan;
pub mod percobaan;
pub mod pribadi;
pub mod ruang;
pub mod tagihan;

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

/// Alamat yang sama tanpa pengumpul sambungan Neon, yaitu tanpa akhiran
/// `-pooler` di nama servernya. Migrasi butuh satu sesi utuh, dan pengumpul
/// sambungan tidak menjaminnya. Alamat selain Neon tidak berubah.
pub fn alamat_langsung(url: &str) -> String {
    let (masuk, server) = url.rsplit_once('@').unwrap_or(("", url));
    let (titik, sisa) = server.split_once('.').unwrap_or((server, ""));
    match titik.strip_suffix("-pooler") {
        Some(titik) if !masuk.is_empty() => format!("{masuk}@{titik}.{sisa}"),
        _ => url.to_owned(),
    }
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

/// Ada tabel atau skema buatan aplikasi di database ini.
pub async fn ada_tabel(pool: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE c.relkind IN ('r', 'p', 'v', 'm', 'S')
               AND n.nspname NOT IN ('pg_catalog', 'information_schema', 'pg_toast'))",
    )
    .fetch_one(pool)
    .await
}

/// Peran untuk membaca data pelanggan, sama seperti di migrasi kedua. Hanya
/// dibutuhkan sebelum memulihkan cadangan ke server yang belum pernah dimigrasi.
pub async fn siapkan_peran(pool: &PgPool) -> Result<(), sqlx::Error> {
    for perintah in [
        "DO $$ BEGIN
             IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'kos_aplikasi') THEN
                 CREATE ROLE kos_aplikasi NOLOGIN;
             END IF;
         END $$",
        "DO $$ BEGIN
             IF NOT pg_has_role(current_user, 'kos_aplikasi', 'SET') THEN
                 EXECUTE format('GRANT kos_aplikasi TO %I WITH INHERIT FALSE, SET TRUE', current_user);
             END IF;
         END $$",
    ] {
        sqlx::query(perintah).execute(pool).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::alamat_langsung;

    #[test]
    fn hanya_akhiran_pooler_di_nama_server_yang_dilepas() {
        let akhir = "ap-southeast-1.aws.neon.tech/kos?sslmode=require";
        let langsung = format!("postgresql://kos:a-pooler.b@ep-uji-1.{akhir}");
        let lewat_pooler = format!("postgresql://kos:a-pooler.b@ep-uji-1-pooler.{akhir}");
        assert_eq!(alamat_langsung(&lewat_pooler), langsung);
        assert_eq!(alamat_langsung(&langsung), langsung);

        let lokal = "postgres://kos:kos@127.0.0.1:5433/kos";
        assert_eq!(alamat_langsung(lokal), lokal);
    }
}
