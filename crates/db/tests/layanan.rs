use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use kos_db::{MIGRASI, layanan};
use sqlx::PgPool;

#[sqlx::test(migrator = "MIGRASI")]
async fn detak_tidak_pernah_mundur(pool: PgPool) -> sqlx::Result<()> {
    let baru: Timestamp = "2026-12-26T03:00:10.123456Z".parse().expect("waktu sah");
    let lama: Timestamp = "2026-12-26T03:00:00Z".parse().expect("waktu sah");

    assert_eq!(layanan::detak_terakhir(&pool, "uji").await?, None);
    layanan::catat_detak(&pool, "uji", baru).await?;
    layanan::catat_detak(&pool, "uji", lama).await?;
    assert_eq!(layanan::detak_terakhir(&pool, "uji").await?, Some(baru));
    Ok(())
}

/// Tanggal tagihan disimpan tanpa jam. Uji ini memastikan jiff dan PostgreSQL
/// sepakat, termasuk pada akhir Februari dan tahun kabisat.
#[sqlx::test(migrator = "MIGRASI")]
async fn tanggal_utuh_bolak_balik(pool: PgPool) -> sqlx::Result<()> {
    for teks in ["2026-12-31", "2027-02-28", "2028-02-29"] {
        let tanggal: Date = teks.parse().expect("tanggal sah");
        let (kembali, dari_db): (jiff_sqlx::Date, String) =
            sqlx::query_as("SELECT $1::date, to_char($1::date, 'YYYY-MM-DD')")
                .bind(tanggal.to_sqlx())
                .fetch_one(&pool)
                .await?;
        assert_eq!(kembali.to_jiff(), tanggal);
        assert_eq!(dari_db, teks);
    }
    Ok(())
}
