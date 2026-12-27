//! Hitungan pemakaian fitur selama pilot.
//!
//! Yang disimpan hanya jumlah per kos, hari, fitur, dan peran. Siapa yang
//! memakainya tidak pernah dicatat.

use sqlx::{FromRow, PgPool};

use crate::ruang::Ruang;

/// Ringkasan 30 hari terakhir satu kos, untuk admin platform.
#[derive(Debug, FromRow)]
pub struct Pemakaian {
    pub organisasi: String,
    pub bangunan_3d: i64,
    pub daftar_kamar: i64,
    /// Bangunan 3D yang dibuka penghuni, dihitung terpisah karena mereka tidak punya daftar.
    pub kamar_3d_penghuni: i64,
    pub pembayaran: i64,
    /// Rata-rata detik dari membuka formulir sampai pembayaran tersimpan.
    pub detik_pembayaran: Option<i64>,
    pub pengingat: i64,
    pub pengingat_dibuka: i64,
    /// Penghuni dengan kontrak aktif.
    pub penghuni: i64,
    pub penghuni_berakun: i64,
    pub penghuni_aktif: i64,
}

impl Ruang {
    /// Tambah satu hitungan untuk hari ini di Jakarta.
    pub async fn hitung_pemakaian(
        &mut self,
        fitur: &str,
        peran: &str,
        detik: i32,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO pemakaian (organisasi_id, tanggal, fitur, peran, jumlah, detik)
             VALUES ($1, (now() AT TIME ZONE 'Asia/Jakarta')::date, $2::text::fitur, $3::text::peran, 1, $4)
             ON CONFLICT (organisasi_id, tanggal, fitur, peran)
             DO UPDATE SET jumlah = pemakaian.jumlah + 1, detik = pemakaian.detik + excluded.detik",
        )
        .bind(self.organisasi)
        .bind(fitur)
        .bind(peran)
        .bind(detik)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }
}

/// Pemakaian semua kos. Hanya untuk perintah admin, tidak pernah lewat API.
pub async fn pemakaian(pool: &PgPool) -> Result<Vec<Pemakaian>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.nama AS organisasi, f.bangunan_3d, f.daftar_kamar, f.kamar_3d_penghuni, f.pembayaran,
                f.detik_pembayaran, n.pengingat, n.pengingat_dibuka, h.penghuni, h.penghuni_berakun, h.penghuni_aktif
         FROM organisasi o
         CROSS JOIN LATERAL (
             SELECT coalesce(sum(jumlah) FILTER (WHERE fitur = 'bangunan_3d' AND peran <> 'penghuni'), 0)::bigint AS bangunan_3d,
                    coalesce(sum(jumlah) FILTER (WHERE fitur = 'daftar_kamar'), 0)::bigint AS daftar_kamar,
                    coalesce(sum(jumlah) FILTER (WHERE fitur = 'bangunan_3d' AND peran = 'penghuni'), 0)::bigint AS kamar_3d_penghuni,
                    coalesce(sum(jumlah) FILTER (WHERE fitur = 'catat_pembayaran'), 0)::bigint AS pembayaran,
                    round(sum(detik) FILTER (WHERE fitur = 'catat_pembayaran')
                          / nullif(sum(jumlah) FILTER (WHERE fitur = 'catat_pembayaran'), 0))::bigint AS detik_pembayaran
             FROM pemakaian WHERE organisasi_id = o.id AND tanggal > (now() AT TIME ZONE 'Asia/Jakarta')::date - 30
         ) f
         CROSS JOIN LATERAL (
             SELECT count(*) AS pengingat, count(dibaca_pada) AS pengingat_dibuka
             FROM notifikasi
             WHERE organisasi_id = o.id AND jenis = 'tagihan' AND dibuat_pada > now() - interval '30 days'
         ) n
         CROSS JOIN LATERAL (
             SELECT count(DISTINCT p.id) AS penghuni,
                    count(DISTINCT p.id) FILTER (WHERE a.id IS NOT NULL) AS penghuni_berakun,
                    count(DISTINCT p.id) FILTER (WHERE EXISTS (
                        SELECT FROM sesi s WHERE s.pengguna_id = a.pengguna_id
                          AND s.terakhir_dipakai > now() - interval '30 days')) AS penghuni_aktif
             FROM kontrak k JOIN penghuni p ON p.id = k.penghuni_id
             LEFT JOIN keanggotaan a ON a.id = p.keanggotaan_id AND a.dicabut_pada IS NULL
             WHERE k.organisasi_id = o.id AND k.status = 'aktif'
         ) h
         ORDER BY o.nama, o.id",
    )
    .fetch_all(pool)
    .await
}
