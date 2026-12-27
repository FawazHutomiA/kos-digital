//! Verifikasi dua langkah. Berjalan sebagai pemilik tabel, sama seperti akun.

use kos_domain::akun::Identitas;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct DuaLangkah {
    pub rahasia: Vec<u8>,
    /// Salah selama pemiliknya belum membuktikan kodenya.
    pub aktif: bool,
    /// Kode cadangan yang belum dipakai.
    pub sisa: i64,
}

pub async fn baca(pool: &PgPool, pengguna: Uuid) -> Result<Option<DuaLangkah>, sqlx::Error> {
    sqlx::query_as(
        "SELECT d.rahasia, d.aktif_pada IS NOT NULL AS aktif,
                (SELECT count(*) FROM kode_cadangan c WHERE c.pengguna_id = d.pengguna_id) AS sisa
         FROM dua_langkah d WHERE d.pengguna_id = $1",
    )
    .bind(pengguna)
    .fetch_optional(pool)
    .await
}

/// Simpan rahasia baru yang belum aktif. Salah bila sudah ada yang aktif.
pub async fn siapkan(pool: &PgPool, pengguna: Uuid, rahasia: &[u8]) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query(
        "INSERT INTO dua_langkah AS d (pengguna_id, rahasia) VALUES ($1, $2)
         ON CONFLICT (pengguna_id) DO UPDATE SET rahasia = EXCLUDED.rahasia, dibuat_pada = now()
         WHERE d.aktif_pada IS NULL",
    )
    .bind(pengguna)
    .bind(rahasia)
    .execute(pool)
    .await?;
    Ok(hasil.rows_affected() == 1)
}

/// Aktifkan, simpan kode cadangannya, dan akhiri sesi di perangkat lain.
/// Salah bila rahasianya sudah aktif atau sudah diganti sejak kodenya diperiksa.
pub async fn aktifkan(
    pool: &PgPool,
    pengguna: Uuid,
    sesi: Uuid,
    rahasia: &[u8],
    langkah: i64,
    cadangan: &[Vec<u8>],
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let hasil = sqlx::query(
        "UPDATE dua_langkah SET aktif_pada = now(), langkah_terakhir = $3
         WHERE pengguna_id = $1 AND rahasia = $2 AND aktif_pada IS NULL",
    )
    .bind(pengguna)
    .bind(rahasia)
    .bind(langkah)
    .execute(&mut *tx)
    .await?;
    if hasil.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("INSERT INTO kode_cadangan (pengguna_id, hash) SELECT $1, unnest($2::bytea[])")
        .bind(pengguna)
        .bind(cadangan)
        .execute(&mut *tx)
        .await?;
    for perintah in [
        "DELETE FROM sesi WHERE pengguna_id = $1 AND id <> $2",
        "UPDATE sesi SET dua_langkah = true WHERE pengguna_id = $1 AND id = $2",
    ] {
        sqlx::query(perintah)
            .bind(pengguna)
            .bind(sesi)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Salah bila kode dari langkah ini atau sesudahnya sudah pernah dipakai.
pub async fn pakai_langkah(
    pool: &PgPool,
    pengguna: Uuid,
    langkah: i64,
) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query(
        "UPDATE dua_langkah SET langkah_terakhir = $2
         WHERE pengguna_id = $1 AND aktif_pada IS NOT NULL AND langkah_terakhir < $2",
    )
    .bind(pengguna)
    .bind(langkah)
    .execute(pool)
    .await?;
    Ok(hasil.rows_affected() == 1)
}

/// Setiap kode cadangan hanya berlaku sekali.
pub async fn pakai_cadangan(
    pool: &PgPool,
    pengguna: Uuid,
    hash: &[u8],
) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query("DELETE FROM kode_cadangan WHERE pengguna_id = $1 AND hash = $2")
        .bind(pengguna)
        .bind(hash)
        .execute(pool)
        .await?;
    Ok(hasil.rows_affected() == 1)
}

pub async fn matikan(pool: &PgPool, pengguna: Uuid) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for perintah in [
        "DELETE FROM dua_langkah WHERE pengguna_id = $1",
        "UPDATE sesi SET dua_langkah = false WHERE pengguna_id = $1",
    ] {
        sqlx::query(perintah)
            .bind(pengguna)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// Untuk pemilik yang kehilangan HP dan kode cadangannya. Semua sesinya ikut
/// berakhir. Hanya bisa dari perintah, tidak pernah lewat API.
pub async fn lepas(pool: &PgPool, identitas: &Identitas) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query(
        "WITH orang AS (SELECT p.id FROM pengguna p JOIN dua_langkah d ON d.pengguna_id = p.id
                        WHERE p.email = $1 OR p.nomor_hp = $2
         ), keluar AS (DELETE FROM sesi WHERE pengguna_id IN (SELECT id FROM orang))
         DELETE FROM dua_langkah WHERE pengguna_id IN (SELECT id FROM orang)",
    )
    .bind(identitas.email())
    .bind(identitas.nomor_hp())
    .execute(pool)
    .await?;
    Ok(hasil.rows_affected() == 1)
}
