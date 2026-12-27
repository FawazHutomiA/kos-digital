//! Catatan berkas unggahan. Isinya ada di penyimpanan, bukan di database.

use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::ruang::Ruang;

/// Pemilik sebuah berkas. Berkas hanya bisa dilampirkan di tempat ia diunggah.
#[derive(Debug, Clone, Copy)]
pub enum Pemilik {
    /// Bukti transfer.
    Kontrak(Uuid),
    /// Foto keluhan dan nota.
    Properti(Uuid),
}

impl Pemilik {
    fn kontrak(self) -> Option<Uuid> {
        match self {
            Self::Kontrak(id) => Some(id),
            Self::Properti(_) => None,
        }
    }

    fn properti(self) -> Option<Uuid> {
        match self {
            Self::Kontrak(_) => None,
            Self::Properti(id) => Some(id),
        }
    }
}

#[derive(Debug, FromRow)]
pub struct Berkas {
    pub id: Uuid,
    pub jenis: String,
}

/// Letak isi berkas di penyimpanan.
pub fn letak_berkas(organisasi: Uuid, berkas: Uuid) -> String {
    format!("bukti/{organisasi}/{berkas}")
}

/// Semua tempat sebuah berkas bisa dipakai. Tabel baru yang memakai berkas wajib
/// ditambahkan di sini, walaupun kunci asingnya tetap menolak penghapusan yang keliru.
const BEBAS: &str = "NOT EXISTS (SELECT FROM pembayaran p WHERE p.berkas_id = b.id)
    AND NOT EXISTS (SELECT FROM keluhan_foto f WHERE f.berkas_id = b.id)
    AND NOT EXISTS (SELECT FROM pengeluaran x WHERE x.berkas_id = b.id)";

impl Ruang {
    pub async fn buat_berkas(
        &mut self,
        id: Uuid,
        pemilik: Pemilik,
        jenis: &str,
        ukuran: i32,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO berkas (id, organisasi_id, kontrak_id, properti_id, jenis, ukuran, pengunggah_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(self.organisasi)
        .bind(pemilik.kontrak())
        .bind(pemilik.properti())
        .bind(jenis)
        .bind(ukuran)
        .bind(self.pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn satu_berkas(&mut self, id: Uuid) -> Result<Option<Berkas>, sqlx::Error> {
        sqlx::query_as("SELECT id, jenis FROM berkas WHERE id = $1")
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Berkas unggahan pelaku di tempat ini yang belum dipakai.
    pub async fn berkas_bebas(&mut self, pemilik: Pemilik) -> Result<Vec<Uuid>, sqlx::Error> {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT b.id FROM berkas b
             WHERE (b.kontrak_id = $1 OR b.properti_id = $2) AND b.pengunggah_id = $3 AND {BEBAS}"
        )))
        .bind(pemilik.kontrak())
        .bind(pemilik.properti())
        .bind(self.pelaku)
        .fetch_all(self.koneksi())
        .await
    }
}

/// Berkas yang tidak dipakai lagi: yang diunggah lebih dari sehari lalu tetapi
/// tidak pernah dilampirkan, dan bukti milik penghuni yang datanya dihapus.
/// Hasilnya ID dan letak isinya.
pub async fn berkas_lepas(pool: &PgPool) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    let berkas: Vec<(Uuid, Uuid)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT b.organisasi_id, b.id FROM berkas b
         WHERE b.dibuat_pada < now() - interval '1 day' AND {BEBAS}"
    )))
    .fetch_all(pool)
    .await?;
    Ok(berkas
        .into_iter()
        .map(|(organisasi, id)| (id, letak_berkas(organisasi, id)))
        .collect())
}

/// Dipanggil setelah isinya terhapus dari penyimpanan, supaya kegagalan di sana
/// tidak meninggalkan isi tanpa catatan.
pub async fn hapus_catatan_berkas(pool: &PgPool, id: &[Uuid]) -> Result<(), sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM berkas b WHERE b.id = ANY($1) AND {BEBAS}"
    )))
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}
