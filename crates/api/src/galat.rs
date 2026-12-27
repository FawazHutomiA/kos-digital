//! Satu bentuk kesalahan untuk seluruh API.
//!
//! `kode` tetap dan boleh diandalkan frontend. `pesan` untuk dibaca manusia.
//! Penyebab teknis hanya masuk log, tidak pernah dikirim ke luar.

use std::borrow::Cow;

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
    IsianSalah,
    BelumMasuk,
    MasukGagal,
    TidakDiizinkan,
    Bentrok,
    TautanTidakBerlaku,
    TerlaluSering,
    /// Kata sandinya benar, dan akun ini memakai verifikasi dua langkah.
    KodeDiperlukan,
    /// Admin platform belum membuka sesinya dengan verifikasi dua langkah.
    PerluDuaLangkah,
    /// Kosnya hanya-baca karena langganannya berakhir.
    LanggananBerakhir,
    /// Paketnya tidak mencakup ini.
    BatasPaket,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IsiGalat {
    pub kode: KodeGalat,
    /// Kalimat bahasa Indonesia yang aman ditampilkan ke pengguna.
    #[schema(value_type = String)]
    pub pesan: Cow<'static, str>,
    /// Nama isian yang perlu diperbaiki, bila ada.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kolom: Option<&'static str>,
}

#[derive(Debug, thiserror::Error)]
pub enum Galat {
    #[error("tidak ditemukan")]
    TidakDitemukan,
    #[error("metode salah")]
    MetodeSalah,
    #[error("isian salah: {0}")]
    Isian(&'static str, &'static str),
    /// Seperti `Isian`, untuk pesan yang menyebut isi yang salah.
    #[error("isian salah: {0}")]
    IsianRinci(&'static str, String),
    #[error("permintaan tidak bisa dibaca")]
    PermintaanRusak,
    #[error("belum masuk")]
    BelumMasuk,
    #[error("masuk gagal")]
    MasukGagal,
    #[error("perlu kode")]
    PerluKode,
    #[error("perlu dua langkah")]
    PerluDuaLangkah,
    #[error("perlu dua langkah untuk pembayaran")]
    PerluDuaLangkahOwner,
    /// Midtrans tidak bisa dihubungi atau menolak permintaannya.
    #[error("midtrans: {0:#}")]
    Midtrans(kos_bayar::Gagal),
    #[error("tidak diizinkan")]
    TidakDiizinkan,
    #[error("bentrok: {0}")]
    Bentrok(&'static str),
    #[error("tautan tidak berlaku")]
    TautanTidakBerlaku,
    #[error("terlalu sering")]
    TerlaluSering,
    #[error("langganan berakhir")]
    LanggananBerakhir,
    #[error("batas paket: {0}")]
    BatasPaket(&'static str),
    /// Admin platform mencoba lebih dari melihat.
    #[error("akses bantuan hanya melihat")]
    HanyaMelihat,
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("berkas: {0:#}")]
    Berkas(anyhow::Error),
    #[error("kabar: {0:#}")]
    Kabar(anyhow::Error),
    #[error("jadwal: {0:#}")]
    Jadwal(anyhow::Error),
    #[error("kata sandi: {0:#}")]
    KataSandi(anyhow::Error),
}

impl IntoResponse for Galat {
    fn into_response(self) -> Response {
        use KodeGalat as K;
        use StatusCode as S;
        let (status, kode, pesan) = match &self {
            Self::TidakDitemukan => (
                S::NOT_FOUND,
                K::TidakDitemukan,
                "Data yang Anda cari tidak ditemukan.",
            ),
            Self::MetodeSalah => (
                S::METHOD_NOT_ALLOWED,
                K::MetodeSalah,
                "Permintaan ini tidak didukung.",
            ),
            Self::Isian(_, pesan) => (S::UNPROCESSABLE_ENTITY, K::IsianSalah, *pesan),
            Self::IsianRinci(_, pesan) => (S::UNPROCESSABLE_ENTITY, K::IsianSalah, pesan.as_str()),
            Self::PermintaanRusak => (
                S::BAD_REQUEST,
                K::IsianSalah,
                "Isian tidak bisa dibaca. Muat ulang halaman, lalu coba lagi.",
            ),
            Self::BelumMasuk => (
                S::UNAUTHORIZED,
                K::BelumMasuk,
                "Anda belum masuk, atau sesi Anda sudah berakhir.",
            ),
            Self::MasukGagal => (
                S::UNAUTHORIZED,
                K::MasukGagal,
                "Email, nomor HP, atau kata sandi salah.",
            ),
            Self::PerluKode => (
                S::UNAUTHORIZED,
                K::KodeDiperlukan,
                "Isi kode dari aplikasi autentikator Anda.",
            ),
            Self::PerluDuaLangkah => (
                S::FORBIDDEN,
                K::PerluDuaLangkah,
                "Admin platform wajib memakai verifikasi dua langkah. Nyalakan dulu di halaman Akun.",
            ),
            Self::PerluDuaLangkahOwner => (
                S::FORBIDDEN,
                K::PerluDuaLangkah,
                "Nyalakan verifikasi dua langkah di halaman Akun dulu, karena ini menyangkut uang.",
            ),
            Self::Midtrans(_) => {
                tracing::error!(sebab = %self, "permintaan gagal");
                (
                    S::SERVICE_UNAVAILABLE,
                    K::LayananTerganggu,
                    "Midtrans sedang tidak bisa dihubungi. Coba lagi sebentar lagi.",
                )
            }
            Self::TidakDiizinkan => (
                S::FORBIDDEN,
                K::TidakDiizinkan,
                "Peran Anda tidak bisa melakukan ini.",
            ),
            Self::Bentrok(pesan) => (S::CONFLICT, K::Bentrok, *pesan),
            Self::TautanTidakBerlaku => (
                S::GONE,
                K::TautanTidakBerlaku,
                "Tautan ini sudah dipakai atau kedaluwarsa. Minta tautan baru.",
            ),
            Self::TerlaluSering => (
                S::TOO_MANY_REQUESTS,
                K::TerlaluSering,
                "Terlalu banyak percobaan. Coba lagi 15 menit lagi.",
            ),
            Self::LanggananBerakhir => (
                S::FORBIDDEN,
                K::LanggananBerakhir,
                "Kos ini sedang hanya-baca karena langganannya berakhir. Owner bisa melanjutkannya di halaman Langganan.",
            ),
            Self::BatasPaket(pesan) => (S::CONFLICT, K::BatasPaket, *pesan),
            Self::HanyaMelihat => (
                S::FORBIDDEN,
                K::TidakDiizinkan,
                "Akses bantuan hanya untuk melihat, tidak untuk mengubah atau mengunduh.",
            ),
            Self::Database(_)
            | Self::Berkas(_)
            | Self::Kabar(_)
            | Self::Jadwal(_)
            | Self::KataSandi(_) => {
                tracing::error!(sebab = %self, "permintaan gagal");
                (
                    S::SERVICE_UNAVAILABLE,
                    K::LayananTerganggu,
                    "Layanan sedang terganggu. Coba lagi sebentar lagi.",
                )
            }
        };
        let kolom = match &self {
            Self::Isian(kolom, _) | Self::IsianRinci(kolom, _) => Some(*kolom),
            _ => None,
        };
        let pesan = Cow::Owned(pesan.to_owned());
        (status, Json(IsiGalat { kode, pesan, kolom })).into_response()
    }
}

pub async fn tidak_ada() -> Galat {
    Galat::TidakDitemukan
}

pub async fn metode_salah() -> Galat {
    Galat::MetodeSalah
}
