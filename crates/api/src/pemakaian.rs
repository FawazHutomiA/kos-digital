//! Hitungan pemakaian fitur selama pilot. Hanya jumlah, tanpa pelakunya.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    Aplikasi, Galat,
    galat::IsiGalat,
    masuk::{Anggota, Isi},
};

/// Formulir yang ditinggal terbuka tidak boleh merusak rata-ratanya.
const DETIK_TERLAMA: i32 = 600;

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fitur {
    #[serde(rename = "bangunan_3d")]
    Bangunan3d,
    DaftarKamar,
    CatatPembayaran,
}

impl Fitur {
    fn teks(self) -> &'static str {
        match self {
            Self::Bangunan3d => "bangunan_3d",
            Self::DaftarKamar => "daftar_kamar",
            Self::CatatPembayaran => "catat_pembayaran",
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPemakaian {
    fitur: Fitur,
    /// Lamanya, untuk mencatat pembayaran.
    #[schema(required = true)]
    detik: Option<i32>,
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/pemakaian", operation_id = "hitungPemakaian",
    params(("organisasi" = uuid::Uuid, Path)), request_body = IsianPemakaian, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn hitung(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianPemakaian>,
) -> Result<StatusCode, Galat> {
    let detik = match isian.fitur {
        Fitur::CatatPembayaran => isian.detik.unwrap_or(0).clamp(0, DETIK_TERLAMA),
        _ => 0,
    };
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .hitung_pemakaian(isian.fitur.teks(), saya.peran.teks(), detik)
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}
