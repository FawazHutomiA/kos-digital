use axum::{Json, extract::State};
use jiff::Timestamp;
use kos_db::layanan;
use kos_domain::layanan::{Kondisi, kondisi};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{Aplikasi, Galat, galat::IsiGalat};

#[derive(Serialize, ToSchema)]
pub struct Status {
    pub versi_api: &'static str,
    pub versi_database: String,
    /// Waktu menurut database.
    #[schema(value_type = String, format = DateTime)]
    pub waktu: Timestamp,
    pub layanan: Vec<StatusLayanan>,
}

#[derive(Serialize, ToSchema)]
pub struct StatusLayanan {
    pub nama: NamaLayanan,
    pub kondisi: KondisiLayanan,
    /// Kosong bila layanan belum pernah berjalan.
    #[schema(value_type = Option<String>, format = DateTime, required = true)]
    pub terakhir: Option<Timestamp>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NamaLayanan {
    JadwalHarian,
    /// Salinan seluruh database di luar Neon.
    CadanganHarian,
    /// Pengingat tagihan dan pengiriman kabar.
    Pengingat,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KondisiLayanan {
    Berjalan,
    Berhenti,
    BelumPernah,
}

impl From<Kondisi> for KondisiLayanan {
    fn from(k: Kondisi) -> Self {
        match k {
            Kondisi::Berjalan => Self::Berjalan,
            Kondisi::Berhenti => Self::Berhenti,
            Kondisi::BelumPernah => Self::BelumPernah,
        }
    }
}

/// Proses API hidup. Tidak menyentuh database.
#[utoipa::path(get, path = "/hidup", operation_id = "hidup", responses((status = 204)))]
pub async fn hidup() -> axum::http::StatusCode {
    axum::http::StatusCode::NO_CONTENT
}

fn utama(versi: &str) -> &str {
    versi.split(['.', ' ']).next().unwrap_or_default()
}

/// Kondisi seluruh sistem, dibaca langsung dari database.
#[utoipa::path(
    get,
    path = "/status",
    operation_id = "status",
    responses(
        (status = 200, body = Status),
        (status = 503, body = IsiGalat, description = "Database tidak bisa dihubungi"),
    )
)]
pub async fn status(State(app): State<Aplikasi>) -> Result<Json<Status>, Galat> {
    let db = layanan::database(&app.pool).await?;
    let mut semua = Vec::new();
    for (nama, detak) in [
        (NamaLayanan::JadwalHarian, layanan::JADWAL_HARIAN),
        (NamaLayanan::CadanganHarian, layanan::CADANGAN),
        (NamaLayanan::Pengingat, layanan::PENGINGAT),
    ] {
        let terakhir = layanan::detak_terakhir(&app.pool, detak).await?;
        semua.push(StatusLayanan {
            nama,
            kondisi: kondisi(terakhir, db.sekarang).into(),
            terakhir,
        });
    }
    Ok(Json(Status {
        versi_api: env!("CARGO_PKG_VERSION"),
        // Hanya versi utamanya. Selebihnya memudahkan orang mencari celah.
        versi_database: utama(&db.versi).to_owned(),
        waktu: db.sekarang,
        layanan: semua,
    }))
}
