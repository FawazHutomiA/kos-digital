//! Pembatas percobaan masuk, disimpan di database karena API bisa berjalan di
//! beberapa server sekaligus.

use sqlx::PgPool;

/// Catat satu percobaan untuk setiap kunci dalam 15 menit terakhir.
///
/// Dicatat dulu baru dihitung, supaya banyak permintaan serentak tidak lolos
/// bersama-sama. Hasilnya kosong bila salah satu kunci melewati batasnya.
pub async fn catat(
    pool: &PgPool,
    kunci: &[(Vec<u8>, i64)],
) -> Result<Option<Vec<i64>>, sqlx::Error> {
    let (kunci, batas): (Vec<Vec<u8>>, Vec<i64>) = kunci.iter().cloned().unzip();
    let id: Vec<i64> =
        sqlx::query_scalar("INSERT INTO percobaan (kunci) SELECT unnest($1::bytea[]) RETURNING id")
            .bind(&kunci)
            .fetch_all(pool)
            .await?;
    let lewat: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM unnest($1::bytea[], $2::bigint[]) AS b (kunci, batas)
             WHERE (SELECT count(*) FROM percobaan p
                    WHERE p.kunci = b.kunci AND p.waktu > now() - interval '15 minutes') > b.batas
         )",
    )
    .bind(&kunci)
    .bind(&batas)
    .fetch_one(pool)
    .await?;
    if lewat {
        // Percobaan yang ditolak tidak memperpanjang masa tunggu.
        hapus(pool, &id).await?;
        return Ok(None);
    }
    Ok(Some(id))
}

/// Dipanggil setelah berhasil, supaya pemakaian wajar tidak ikut terhitung.
pub async fn hapus(pool: &PgPool, id: &[i64]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM percobaan WHERE id = ANY($1)")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
