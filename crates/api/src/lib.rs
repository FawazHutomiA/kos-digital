//! API HTTP. Semua rute berada di bawah `/api/v1`.

mod ai;
mod akun;
mod berkas;
mod dua_langkah;
mod galat;
mod impor;
mod jadwal;
mod kontrak;
mod kos;
mod kuitansi;
mod langganan;
mod laporan;
mod masuk;
mod notifikasi;
mod online;
mod organisasi;
mod pemakaian;
mod perawatan;
mod platform;
mod pribadi;
pub mod rahasia;
mod status;
mod tabel;
mod tagihan;
pub mod totp;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{
        HeaderName, HeaderValue, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
    },
    response::Response,
    routing::{get, post},
};
use kos_ai::Gemini;
use kos_bayar::Midtrans;
use kos_berkas::Gudang;
use kos_kabar::Pengirim;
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
use uuid::Uuid;

pub use galat::{Galat, KodeGalat};

const ID_PERMINTAAN: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone)]
pub struct Aplikasi {
    pub pool: PgPool,
    pub gudang: Gudang,
    pub pengirim: Pengirim,
    /// Kosong bila kuncinya belum diisi. Hanya jawaban AI yang mati.
    pub ai: Option<Gemini>,
    /// Kosong bila `KUNCI_PEMBAYARAN` belum diisi. Hanya pembayaran online yang mati.
    pub midtrans: Option<Midtrans>,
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
            pengirim: self.pengirim.clone(),
            midtrans: self.midtrans.clone(),
            database: self.database.clone(),
        }
    }

    /// Kirim salinan kabar yang baru saja tersimpan. Kegagalannya tidak pernah
    /// membatalkan permintaan, dan sisanya diurus jadwal setiap jam.
    async fn kabarkan(&self, organisasi: Uuid) {
        let (pool, pengirim) = (self.pool.clone(), self.pengirim.clone());
        let tugas = tokio::spawn(async move {
            let batas = Duration::from_secs(10);
            if let Err(e) = kos_worker::kirim(&pool, &pengirim, Some(organisasi), batas).await {
                tracing::warn!(sebab = format!("{e:#}"), "kabar belum terkirim");
            }
        });
        // Ditunggu sebentar, karena Vercel boleh membekukan server setelah menjawab.
        tokio::time::timeout(Duration::from_secs(3), tugas)
            .await
            .ok();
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
        .routes(routes!(pribadi::atur_akun))
        .routes(routes!(pribadi::ganti_kata_sandi))
        .routes(routes!(pribadi::salinan))
        .routes(routes!(pribadi::hapus_akun))
        .routes(routes!(dua_langkah::buka, dua_langkah::siapkan))
        .routes(routes!(dua_langkah::aktifkan))
        .routes(routes!(dua_langkah::matikan))
        .routes(routes!(organisasi::buat))
        .routes(routes!(pribadi::tutup, pribadi::batal_tutup))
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
        .routes(routes!(kontrak::atur_penghuni, pribadi::hapus_penghuni))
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
        .routes(routes!(online::buka, online::sambungkan, online::lepas))
        .routes(routes!(online::coba))
        .routes(routes!(online::bayar))
        .routes(routes!(online::periksa))
        .routes(routes!(online::bereskan))
        .routes(routes!(online::kembalikan))
        .routes(routes!(notifikasi::kotak_masuk))
        .routes(routes!(notifikasi::baca))
        .routes(routes!(notifikasi::daftar_pengumuman, notifikasi::umumkan))
        .routes(routes!(notifikasi::tarik))
        .routes(routes!(notifikasi::atur_pengingat))
        .routes(routes!(notifikasi::pengaturan, notifikasi::atur))
        .routes(routes!(notifikasi::nyalakan, notifikasi::matikan))
        .routes(routes!(notifikasi::coba))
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
        .routes(routes!(laporan::buka))
        .routes(routes!(laporan::unduh))
        .routes(routes!(pemakaian::hitung))
        .routes(routes!(langganan::buka, langganan::pilih))
        .routes(routes!(langganan::batalkan))
        .routes(routes!(langganan::bayar))
        .routes(routes!(
            langganan::buka_bantuan,
            langganan::izinkan,
            langganan::hentikan
        ))
        .routes(routes!(langganan::ekspor))
        .routes(routes!(platform::buka))
        .routes(routes!(platform::sahkan))
        .routes(routes!(platform::tolak))
        .routes(routes!(platform::perpanjang))
        .routes(routes!(platform::atur))
        .routes(routes!(ai::keadaan, ai::atur))
        .routes(routes!(ai::cepat))
        .routes(routes!(ai::tanya))
        // Hanya unggahan yang boleh besar. Batas umumnya ada di bawah.
        .merge(
            OpenApiRouter::new()
                .routes(routes!(tagihan::unggah))
                .routes(routes!(berkas::unggah))
                .layer(DefaultBodyLimit::max(berkas::BATAS_BERKAS)),
        )
        .merge(
            OpenApiRouter::new()
                .routes(routes!(impor::impor))
                .layer(DefaultBodyLimit::max(impor::BATAS_FILE)),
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
        // Dipanggil Midtrans, bukan oleh frontend.
        .route("/api/v1/midtrans/kabar", post(online::kabar))
        .fallback(galat::tidak_ada)
        .method_not_allowed_fallback(galat::metode_salah)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(15),
        ))
        // Di luar batas 15 detik, karena pekerjaan harian boleh lebih lama.
        .route("/api/v1/cron/harian", get(jadwal::harian))
        .route("/api/v1/cron/pengingat", get(jadwal::pengingat))
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        // Jawaban berisi data pribadi, jadi tidak boleh disimpan perantara mana pun.
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            |r: &Response| {
                // Kompresi menahan jawaban asisten sampai selesai, jadi alirannya tidak boleh diubah.
                let mengalir = r
                    .headers()
                    .get(CONTENT_TYPE)
                    .is_some_and(|t| t == "text/event-stream");
                Some(HeaderValue::from_static(if mengalir {
                    "no-store, no-transform"
                } else {
                    "no-store"
                }))
            },
        ))
        .layer(SetResponseHeaderLayer::overriding(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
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
