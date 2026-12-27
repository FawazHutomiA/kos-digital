//! Persetujuan owner atas asisten AI, dan pemakaiannya untuk kuota dan biaya.

use jiff::Timestamp;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{akun::PeranDb, ruang::Ruang};

#[derive(Debug, FromRow)]
pub struct PengaturanAi {
    pub aktif: bool,
    pub ketentuan: i16,
    pub disetujui_oleh: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub disetujui_pada: Timestamp,
}

/// Pertanyaan yang sudah terpakai. Yang gagal tidak dihitung ke kuota kos.
#[derive(Debug, Clone, Copy, FromRow)]
pub struct Terpakai {
    /// Seluruh kos dalam bulan ini, menurut waktu Jakarta.
    pub sebulan: i64,
    /// Oleh pelaku dalam 24 jam, termasuk yang gagal.
    pub sehari: i64,
    /// Oleh pelaku dalam satu menit, termasuk yang gagal.
    pub semenit: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct HasilAi {
    pub berhasil: bool,
    pub masuk: i64,
    pub cache: i64,
    pub keluar: i64,
    pub biaya: i64,
}

impl Ruang {
    /// Mulai dari sini PostgreSQL menolak semua perubahan.
    pub async fn kunci_baca(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("SET TRANSACTION READ ONLY")
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn pengaturan_ai(&mut self) -> Result<Option<PengaturanAi>, sqlx::Error> {
        sqlx::query_as(
            "SELECT a.aktif, a.ketentuan, p.nama AS disetujui_oleh, a.disetujui_pada
             FROM pengaturan_ai a JOIN pengguna p ON p.id = a.disetujui_oleh",
        )
        .fetch_optional(self.koneksi())
        .await
    }

    pub async fn nyalakan_ai(&mut self, ketentuan: i16) -> Result<(), sqlx::Error> {
        let (organisasi, pelaku) = (self.organisasi, self.pelaku);
        sqlx::query(
            "INSERT INTO pengaturan_ai (organisasi_id, aktif, ketentuan, disetujui_oleh)
             VALUES ($1, true, $2, $3)
             ON CONFLICT (organisasi_id) DO UPDATE
             SET aktif = true, ketentuan = excluded.ketentuan,
                 disetujui_oleh = excluded.disetujui_oleh, disetujui_pada = now()",
        )
        .bind(organisasi)
        .bind(ketentuan)
        .bind(pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn matikan_ai(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE pengaturan_ai SET aktif = false")
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    /// Pertanyaan yang datang bersamaan menjadi bergiliran, supaya kuotanya tidak terlewati.
    pub async fn antre_ai(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('ai' || $1::text, 0))")
            .bind(self.organisasi)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn terpakai_ai(&mut self) -> Result<Terpakai, sqlx::Error> {
        let pelaku = self.pelaku;
        sqlx::query_as(
            "SELECT count(*) FILTER (WHERE hasil <> 'gagal' AND dibuat_pada >=
                        date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta') AT TIME ZONE 'Asia/Jakarta') AS sebulan,
                    count(*) FILTER (WHERE pengguna_id = $1 AND dibuat_pada > now() - interval '1 day') AS sehari,
                    count(*) FILTER (WHERE pengguna_id = $1 AND dibuat_pada > now() - interval '1 minute') AS semenit
             FROM pemakaian_ai WHERE dibuat_pada > now() - interval '32 days'",
        )
        .bind(pelaku)
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn mulai_ai(&mut self, peran: PeranDb, model: &str) -> Result<Uuid, sqlx::Error> {
        let (organisasi, pelaku) = (self.organisasi, self.pelaku);
        sqlx::query_scalar(
            "INSERT INTO pemakaian_ai (organisasi_id, pengguna_id, peran, model)
             VALUES ($1, $2, $3::text::peran, $4) RETURNING id",
        )
        .bind(organisasi)
        .bind(pelaku)
        .bind(peran.0.teks())
        .bind(model)
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn selesai_ai(&mut self, id: Uuid, h: HasilAi) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE pemakaian_ai
             SET hasil = CASE WHEN $2 THEN 'selesai' ELSE 'gagal' END::hasil_ai,
                 token_masuk = $3, token_cache = $4, token_keluar = $5, biaya = $6
             WHERE id = $1",
        )
        .bind(id)
        .bind(h.berhasil)
        .bind(h.masuk)
        .bind(h.cache)
        .bind(h.keluar)
        .bind(h.biaya)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }
}
