use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
};
use jiff::Timestamp;
use subtle::ConstantTimeEq;

use crate::{Aplikasi, Galat};

/// Dipanggil Vercel Schedules sekali sehari. Aman dipanggil berulang.
pub async fn harian(State(app): State<Aplikasi>, header: HeaderMap) -> Result<StatusCode, Galat> {
    periksa(&app, &header)?;
    kos_worker::harian(&app.lingkungan())
        .await
        .map_err(Galat::Jadwal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Dipanggil Vercel Schedules setiap jam di siang hari. Aman dipanggil berulang.
pub async fn pengingat(
    State(app): State<Aplikasi>,
    header: HeaderMap,
) -> Result<StatusCode, Galat> {
    periksa(&app, &header)?;
    kos_worker::ingatkan(&app.lingkungan(), Timestamp::now())
        .await
        .map_err(Galat::Jadwal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pemanggil tanpa kata kunci mendapat "tidak ditemukan", sama seperti alamat
/// yang memang tidak ada.
fn periksa(app: &Aplikasi, header: &HeaderMap) -> Result<(), Galat> {
    let diberi = header
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    let sah = match (&app.rahasia_cron, diberi) {
        (Some(rahasia), Some(diberi)) => rahasia.as_bytes().ct_eq(diberi.as_bytes()).into(),
        _ => false,
    };
    if !sah {
        tracing::warn!("jadwal ditolak: kata kunci salah atau CRON_SECRET belum diisi");
        return Err(Galat::TidakDitemukan);
    }
    Ok(())
}
