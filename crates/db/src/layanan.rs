use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;

pub const JADWAL_HARIAN: &str = "jadwal_harian";
pub const ANTREAN: &str = "antrean";
pub const CADANGAN: &str = "cadangan";
pub const PENGINGAT: &str = "pengingat";

pub struct Database {
    pub versi: String,
    pub sekarang: Timestamp,
}

pub async fn database(pool: &PgPool) -> Result<Database, sqlx::Error> {
    let (versi, sekarang): (String, jiff_sqlx::Timestamp) =
        sqlx::query_as("SELECT current_setting('server_version'), now()")
            .fetch_one(pool)
            .await?;
    Ok(Database {
        versi,
        sekarang: sekarang.to_jiff(),
    })
}

pub async fn catat_detak(pool: &PgPool, nama: &str, waktu: Timestamp) -> Result<(), sqlx::Error> {
    // GREATEST menjaga agar proses yang terlambat tidak memundurkan waktu.
    sqlx::query(
        "INSERT INTO detak_layanan (nama, terakhir) VALUES ($1, $2)
         ON CONFLICT (nama) DO UPDATE
         SET terakhir = GREATEST(detak_layanan.terakhir, EXCLUDED.terakhir)",
    )
    .bind(nama)
    .bind(waktu.to_sqlx())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn detak_terakhir(pool: &PgPool, nama: &str) -> Result<Option<Timestamp>, sqlx::Error> {
    let waktu: Option<jiff_sqlx::Timestamp> =
        sqlx::query_scalar("SELECT terakhir FROM detak_layanan WHERE nama = $1")
            .bind(nama)
            .fetch_optional(pool)
            .await?;
    Ok(waktu.map(|w| w.to_jiff()))
}
