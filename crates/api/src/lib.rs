//! API HTTP. Semua rute berada di bawah `/api/v1`.

mod galat;
mod status;

use std::time::Duration;

use axum::{
    Router,
    http::{HeaderName, Request, StatusCode},
};
use sqlx::PgPool;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, RequestId, SetRequestIdLayer},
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
}

#[derive(OpenApi)]
#[openapi(info(title = "Kos Digital", description = "API SaaS pengelolaan kos."))]
struct Dokumen;

fn rute() -> OpenApiRouter<Aplikasi> {
    let v1 = OpenApiRouter::new()
        .routes(routes!(status::hidup))
        .routes(routes!(status::status));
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
        .with_state(state)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(15),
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
