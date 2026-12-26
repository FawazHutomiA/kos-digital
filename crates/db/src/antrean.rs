use sqlx::PgPool;

/// Pekerjaan yang sudah waktunya dikerjakan tetapi belum selesai.
pub async fn tersisa(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM apalis.jobs
         WHERE run_at < now()
           AND (status IN ('Pending', 'Queued', 'Running')
                OR (status = 'Failed' AND attempts < max_attempts))",
    )
    .fetch_one(pool)
    .await
}
