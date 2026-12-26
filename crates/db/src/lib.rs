//! Satu-satunya tempat yang menulis SQL.

pub mod akun;
pub mod antrean;
pub mod kontrak;
pub mod kos;
pub mod layanan;
pub mod percobaan;
pub mod ruang;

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
