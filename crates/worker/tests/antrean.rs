use std::time::Duration;

use apalis::prelude::*;
use kos_berkas::Gudang;
use kos_db::{MIGRASI, layanan};
use kos_kabar::Pengirim;
use kos_worker::{Lingkungan, Pekerjaan, kerjakan, siapkan_antrean};
use sqlx::PgPool;

#[sqlx::test(migrator = "MIGRASI")]
async fn pekerjaan_ganda_hanya_masuk_sekali_dan_selesai(pool: PgPool) {
    let mut antrean = siapkan_antrean(&pool).await.expect("antrean siap");
    for _ in 0..2 {
        let tugas = TaskBuilder::new(Pekerjaan::PeriksaAntrean)
            .idempotency_key("uji-2026-12")
            .build();
        // Kunci yang sama boleh ditolak atau diabaikan, asalkan tidak tersimpan dua kali.
        let _ = antrean.push_task(tugas).await;
    }
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM apalis.jobs")
        .fetch_one(&pool)
        .await
        .expect("tabel antrean ada");
    assert_eq!(jumlah, 1);

    let selesai = {
        let pool = pool.clone();
        async move {
            for _ in 0..100 {
                if let Ok(Some(_)) = layanan::detak_terakhir(&pool, layanan::ANTREAN).await {
                    return Ok::<_, std::io::Error>(());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(std::io::Error::other(
                "pekerjaan tidak selesai dalam 10 detik",
            ))
        }
    };
    WorkerBuilder::new("uji")
        .backend(antrean)
        .data(Lingkungan {
            pool,
            gudang: Gudang::Mati,
            pengirim: Pengirim::dari_lingkungan().expect("pengirim"),
            midtrans: None,
            database: None,
        })
        .build(kerjakan)
        .run_until(selesai)
        .await
        .expect("pekerjaan selesai");
}
