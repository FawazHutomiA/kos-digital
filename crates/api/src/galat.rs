//! Satu bentuk kesalahan untuk seluruh API.
//!
//! `kode` tetap dan boleh diandalkan frontend. `pesan` untuk dibaca manusia.
//! Penyebab teknis hanya masuk log, tidak pernah dikirim ke luar.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KodeGalat {
    TidakDitemukan,
    MetodeSalah,
    LayananTerganggu,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IsiGalat {
    pub kode: KodeGalat,
    /// Kalimat bahasa Indonesia yang aman ditampilkan ke pengguna.
    pub pesan: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum Galat {
    #[error("tidak ditemukan")]
    TidakDitemukan,
    #[error("metode salah")]
    MetodeSalah,
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("jadwal: {0:#}")]
    Jadwal(anyhow::Error),
}

impl IntoResponse for Galat {
    fn into_response(self) -> Response {
        let (status, kode, pesan) = match &self {
            Self::TidakDitemukan => (
                StatusCode::NOT_FOUND,
                KodeGalat::TidakDitemukan,
                "Data yang Anda cari tidak ditemukan.",
            ),
            Self::MetodeSalah => (
                StatusCode::METHOD_NOT_ALLOWED,
                KodeGalat::MetodeSalah,
                "Permintaan ini tidak didukung.",
            ),
            Self::Database(_) | Self::Jadwal(_) => {
                tracing::error!(sebab = %self, "permintaan gagal");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    KodeGalat::LayananTerganggu,
                    "Layanan sedang terganggu. Coba lagi sebentar lagi.",
                )
            }
        };
        (status, Json(IsiGalat { kode, pesan })).into_response()
    }
}

pub async fn tidak_ada() -> Galat {
    Galat::TidakDitemukan
}

pub async fn metode_salah() -> Galat {
    Galat::MetodeSalah
}
