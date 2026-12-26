//! API HTTP. Semua rute berada di bawah `/api/v1`.

mod akun;
mod berkas;
mod galat;
mod jadwal;
mod kontrak;
mod kos;
mod kuitansi;
mod masuk;
mod organisasi;
mod perawatan;
pub mod rahasia;
mod status;
mod tagihan;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderName, HeaderValue, Request, StatusCode, header::CACHE_CONTROL},
    routing::get,
};
use kos_berkas::Gudang;
use kos_worker::Lingkungan;
use sqlx::PgPool;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, RequestId, SetRequestIdLayer},
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_axum::{router::OpenApiRouter, routes};

pub use galat::{Galat, KodeGalat};

const ID_PERMINTAAN: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone)]
pub struct Aplikasi {
    pub pool: PgPool,
    pub gudang: Gudang,
    /// Alamat database untuk pencadangan harian.
    pub database: Option<Arc<str>>,
    /// Kata kunci dari Vercel Schedules. Bila kosong, jadwal tidak bisa dipanggil.
    pub rahasia_cron: Option<Arc<str>>,
}

impl Aplikasi {
    fn lingkungan(&self) -> Lingkungan {
        Lingkungan {
            pool: self.pool.clone(),
            gudang: self.gudang.clone(),
            database: self.database.clone(),
        }
    }
}

#[derive(OpenApi)]
#[openapi(info(title = "Tom Kos", description = "API SaaS pengelolaan kos."))]
struct Dokumen;

fn rute() -> OpenApiRouter<Aplikasi> {
    let v1 = OpenApiRouter::new()
        .routes(routes!(status::hidup))
        .routes(routes!(status::status))
        .routes(routes!(akun::daftar))
        .routes(routes!(akun::masuk))
        .routes(routes!(akun::keluar))
        .routes(routes!(akun::saya))
        .routes(routes!(akun::daftar_sesi))
        .routes(routes!(akun::akhiri_sesi))
        .routes(routes!(akun::sandi_baru))
        .routes(routes!(akun::periksa_undangan))
        .routes(routes!(akun::gabung))
        .routes(routes!(akun::terima_undangan))
        .routes(routes!(organisasi::buat))
        .routes(routes!(kos::daftar_properti, kos::buat_properti))
        .routes(routes!(kos::buka_properti, kos::atur_properti))
        .routes(routes!(kos::buat_tipe))
        .routes(routes!(kos::atur_tipe, kos::hapus_tipe))
        .routes(routes!(kos::tambah_kamar))
        .routes(routes!(kos::buka_kamar, kos::atur_kamar))
        .routes(routes!(kos::arsipkan_kamar))
        .routes(routes!(kos::atur_barang))
        .routes(routes!(kos::ganti_barang))
        .routes(routes!(kontrak::daftar, kontrak::buat))
        .routes(routes!(kontrak::buka))
        .routes(routes!(kontrak::setujui))
        .routes(routes!(kontrak::batalkan))
        .routes(routes!(kontrak::perpanjang))
        .routes(routes!(kontrak::pindah))
        .routes(routes!(kontrak::atur_jaminan))
        .routes(routes!(kontrak::rencana_keluar))
        .routes(routes!(kontrak::akhiri))
        .routes(routes!(kontrak::atur_penghuni))
        .routes(routes!(kontrak::undang))
        .routes(routes!(tagihan::daftar))
        .routes(routes!(tagihan::buka))
        .routes(routes!(tagihan::daftar_pembayaran))
        .routes(routes!(tagihan::catat))
        .routes(routes!(tagihan::sahkan))
        .routes(routes!(tagihan::batalkan))
        .routes(routes!(tagihan::buka_kuitansi))
        .routes(routes!(tagihan::buka_bukti))
        .routes(routes!(tagihan::batalkan_tagihan))
        .routes(routes!(tagihan::hapus_denda))
        .routes(routes!(tagihan::atur))
        .routes(routes!(perawatan::daftar, perawatan::buat))
        .routes(routes!(perawatan::buka))
        .routes(routes!(perawatan::maju))
        .routes(routes!(perawatan::buka_foto))
        .routes(routes!(
            perawatan::daftar_pengeluaran,
            perawatan::catat_pengeluaran
        ))
        .routes(routes!(perawatan::batalkan_pengeluaran))
        .routes(routes!(perawatan::buka_nota))
        .routes(routes!(perawatan::catat_servis))
        .routes(routes!(perawatan::daftar_saran))
        .routes(routes!(perawatan::atur_harga))
        // Hanya unggahan yang boleh besar. Batas umumnya ada di bawah.
        .merge(
            OpenApiRouter::new()
                .routes(routes!(tagihan::unggah))
                .routes(routes!(berkas::unggah))
                .layer(DefaultBodyLimit::max(berkas::BATAS_BERKAS)),
        )
        .routes(routes!(organisasi::daftar_anggota))
        .routes(routes!(organisasi::atur_anggota, organisasi::cabut_anggota))
        .routes(routes!(organisasi::buat_tautan_sandi))
        .routes(routes!(
            organisasi::daftar_undangan,
            organisasi::buat_undangan
        ))
        .routes(routes!(organisasi::batalkan_undangan))
        .routes(routes!(organisasi::riwayat));
    OpenApiRouter::with_openapi(Dokumen::openapi()).nest("/api/v1", v1)
}

/// Spesifikasi yang menjadi sumber klien frontend.
pub fn openapi() -> utoipa::openapi::OpenApi {
    rute().split_for_parts().1
}

pub fn aplikasi(state: Aplikasi) -> Router {
    let (router, _) = rute().split_for_parts();
    router
        .fallback(galat::tidak_ada)
        .method_not_allowed_fallback(galat::metode_salah)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(15),
        ))
        // Di luar batas 15 detik, karena pekerjaan harian boleh lebih lama.
        .route("/api/v1/cron/harian", get(jadwal::harian))
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        // Jawaban berisi data pribadi, jadi tidak boleh disimpan perantara mana pun.
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(
            TraceLayer::new_for_http().make_span_with(|req: &Request<_>| {
                let id = req
                    .extensions()
                    .get::<RequestId>()
                    .and_then(|id| id.header_value().to_str().ok())
                    .unwrap_or("-");
                // Hanya path yang dicatat. Query bisa berisi data pribadi.
                tracing::info_span!("permintaan", metode = %req.method(), path = req.uri().path(), id)
            }),
        )
        .layer(PropagateRequestIdLayer::new(ID_PERMINTAAN))
        .layer(SetRequestIdLayer::new(ID_PERMINTAAN, MakeRequestUuid))
}
