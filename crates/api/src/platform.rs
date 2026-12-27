//! Konsol admin platform: pelanggan, pembayaran langganan, dan pengaturannya.
//!
//! Tidak ada data penghuni di sini. Membuka isi sebuah kos memakai rute yang
//! sama dengan owner, dan hanya bisa selama owner mengizinkan.

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, request::Parts},
};
use jiff::{Timestamp, civil::Date};
use kos_db::langganan;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    galat::IsiGalat,
    langganan::{KeadaanLangganan, PaketApi, TagihanLangganan, hari_ini, keadaan},
    masuk::{Isi, Jalur, Masuk, tolak_admin},
};

/// Pengguna yang terdaftar sebagai admin platform dan membuka sesinya dengan
/// verifikasi dua langkah. Selain itu alamatnya seperti
/// tidak ada.
pub struct Admin {
    pub id: Uuid,
}

impl FromRequestParts<Aplikasi> for Admin {
    type Rejection = Galat;

    async fn from_request_parts(bagian: &mut Parts, app: &Aplikasi) -> Result<Self, Galat> {
        let Masuk {
            pengguna,
            dua_langkah,
            ..
        } = Masuk::from_request_parts(bagian, app).await?;
        if !dua_langkah {
            return Err(tolak_admin(app, pengguna.id).await?);
        }
        if langganan::admin(&app.pool, pengguna.id).await? {
            Ok(Self { id: pengguna.id })
        } else {
            Err(Galat::TidakDitemukan)
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Pelanggan {
    pub id: Uuid,
    pub nama: String,
    /// Nama dan kontak setiap owner.
    pub owner: Vec<String>,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
    pub paket: PaketApi,
    pub keadaan: KeadaanLangganan,
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub sampai: Option<Date>,
    pub kamar: i64,
    /// Jumlah kamar pada pembayaran terakhir.
    #[schema(required = true)]
    pub kamar_dibayar: Option<i32>,
    pub penjaga: i64,
    pub ai_sebulan: i64,
    /// Owner sedang mengizinkan akses bantuan.
    pub bantuan: bool,
}

#[derive(Serialize, ToSchema)]
pub struct TagihanPelanggan {
    pub organisasi: Uuid,
    pub nama: String,
    pub tagihan: TagihanLangganan,
}

#[derive(Serialize, ToSchema)]
pub struct Konsol {
    pub pelanggan: Vec<Pelanggan>,
    /// Yang menunggu diperiksa lebih dulu.
    pub tagihan: Vec<TagihanPelanggan>,
    pub cara_bayar: String,
}

#[utoipa::path(get, path = "/admin", operation_id = "bukaKonsol", responses(
    (status = 200, body = Konsol),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(State(app): State<Aplikasi>, _admin: Admin) -> Result<Json<Konsol>, Galat> {
    let pelanggan = langganan::pelanggan(&app.pool).await?;
    let tagihan = langganan::semua_faktur(&app.pool).await?;
    Ok(Json(Konsol {
        pelanggan: pelanggan
            .into_iter()
            .map(|p| {
                let l = p.langganan.into();
                Pelanggan {
                    id: p.id,
                    nama: p.nama,
                    owner: p.owner,
                    dibuat_pada: p.dibuat_pada,
                    paket: p.langganan.paket.into(),
                    keadaan: keadaan(&l),
                    sampai: l.sampai,
                    kamar: p.isi.kamar,
                    kamar_dibayar: p.kamar_dibayar,
                    penjaga: p.isi.penjaga,
                    ai_sebulan: p.ai_sebulan,
                    bantuan: p.bantuan,
                }
            })
            .collect(),
        tagihan: tagihan
            .into_iter()
            .map(|f| TagihanPelanggan {
                organisasi: f.organisasi_id,
                nama: f.organisasi.clone(),
                tagihan: f.into(),
            })
            .collect(),
        cara_bayar: langganan::cara_bayar(&app.pool).await?,
    }))
}

async fn kabari(app: &Aplikasi, organisasi: Uuid, judul: String, isi: &str) {
    // Keputusannya sudah tersimpan, jadi kabar yang gagal tidak membatalkannya.
    match langganan::kabari(&app.pool, organisasi, None, judul, isi.to_owned()).await {
        Ok(()) => app.kabarkan(organisasi).await,
        Err(sebab) => tracing::error!(%sebab, "kabar langganan tidak tersimpan"),
    }
}

/// Uangnya sudah masuk. Paketnya langsung berjalan.
#[utoipa::path(post, path = "/admin/tagihan/{faktur}/sahkan", operation_id = "sahkanLangganan",
    params(("faktur" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn sahkan(
    State(app): State<Aplikasi>,
    admin: Admin,
    Jalur(id): Jalur<Uuid>,
) -> Result<StatusCode, Galat> {
    let (organisasi, paket, sampai) = langganan::sahkan_faktur(&app.pool, admin.id, id, hari_ini())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let judul = format!("Paket {} sudah aktif", paket.nama());
    let isi = format!(
        "Pembayaran langganan diterima. Berlaku sampai {}.",
        crate::kuitansi::tanggal(sampai)
    );
    kabari(&app, organisasi, judul, &isi).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianTolak {
    alasan: String,
}

/// Transfernya tidak ditemukan. Owner bisa memperbaikinya.
#[utoipa::path(post, path = "/admin/tagihan/{faktur}/tolak", operation_id = "tolakLangganan",
    params(("faktur" = Uuid, Path)), request_body = IsianTolak, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn tolak(
    State(app): State<Aplikasi>,
    admin: Admin,
    Jalur(id): Jalur<Uuid>,
    Isi(isian): Isi<IsianTolak>,
) -> Result<StatusCode, Galat> {
    let alasan = alasan_sah(&isian.alasan)?;
    let organisasi = langganan::tolak_faktur(&app.pool, admin.id, id, &alasan)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let judul = "Pembayaran langganan belum ditemukan".to_owned();
    kabari(
        &app,
        organisasi,
        judul,
        "Buka halaman Langganan untuk melihat alasannya.",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

fn alasan_sah(teks: &str) -> Result<String, Galat> {
    let teks = teks.trim();
    if (1..=200).contains(&teks.chars().count()) {
        Ok(teks.to_owned())
    } else {
        Err(Galat::Isian(
            "alasan",
            "Isi alasannya, paling panjang 200 huruf.",
        ))
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianTambahMasa {
    hari: i32,
    alasan: String,
}

/// Tambah masa berlaku tanpa tagihan, misalnya untuk pelanggan pilot.
#[utoipa::path(post, path = "/admin/pelanggan/{pelanggan}/perpanjang", operation_id = "perpanjangPelanggan",
    params(("pelanggan" = Uuid, Path)), request_body = IsianTambahMasa, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn perpanjang(
    State(app): State<Aplikasi>,
    admin: Admin,
    Jalur(organisasi): Jalur<Uuid>,
    Isi(isian): Isi<IsianTambahMasa>,
) -> Result<StatusCode, Galat> {
    if !(1..=366).contains(&isian.hari) {
        return Err(Galat::Isian("hari", "Isi 1 sampai 366 hari."));
    }
    let alasan = alasan_sah(&isian.alasan)?;
    let (pool, hari) = (&app.pool, isian.hari);
    let sampai = langganan::perpanjang(pool, admin.id, organisasi, hari, &alasan, hari_ini())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let judul = format!("Masa berlaku ditambah {hari} hari");
    let isi = format!(
        "Sekarang berlaku sampai {}.",
        crate::kuitansi::tanggal(sampai)
    );
    kabari(&app, organisasi, judul, &isi).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPlatform {
    /// Rekening tujuan dan petunjuk transfer. Kosong berarti langganan berbayar ditutup.
    cara_bayar: String,
}

#[utoipa::path(put, path = "/admin/pengaturan", operation_id = "aturPlatform", request_body = IsianPlatform, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur(
    State(app): State<Aplikasi>,
    admin: Admin,
    Isi(isian): Isi<IsianPlatform>,
) -> Result<StatusCode, Galat> {
    let isi = isian.cara_bayar.trim();
    if isi.chars().count() > 500 {
        return Err(Galat::Isian("cara_bayar", "Paling panjang 500 huruf."));
    }
    langganan::atur_cara_bayar(&app.pool, admin.id, isi).await?;
    Ok(StatusCode::NO_CONTENT)
}
