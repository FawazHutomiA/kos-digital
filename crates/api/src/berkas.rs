//! Unggah dan buka berkas: bukti transfer, foto keluhan, dan nota.

use axum::{
    Json,
    body::{Body, Bytes},
    extract::{State, rejection::BytesRejection},
    http::{
        StatusCode,
        header::{
            CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
        },
    },
    response::Response,
};
use kos_db::{
    berkas::{Pemilik, letak_berkas},
    ruang::Ruang,
};
use kos_domain::akun::Peran;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::Dibuat,
    galat::IsiGalat,
    masuk::{Anggota, Jalur},
};

/// Vercel menolak kiriman di atas 4,5 MB.
pub const BATAS_BERKAS: usize = 4 * 1024 * 1024;

/// Unggahan yang belum dipakai, per orang dan per tempat.
const BATAS_BEBAS: usize = 10;

/// Browser tidak boleh menebak jenisnya atau menjalankan apa pun di dalamnya.
pub fn kirim_berkas(jenis: &str, nama: &str, isi: Vec<u8>) -> Result<Response, Galat> {
    Response::builder()
        .header(CONTENT_TYPE, jenis)
        .header(CONTENT_DISPOSITION, format!("inline; filename=\"{nama}\""))
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox")
        .body(Body::from(isi))
        .map_err(|e| Galat::Berkas(e.into()))
}

/// Kirim isi satu berkas. Hak aksesnya harus sudah diperiksa pemanggil.
pub async fn kirim_isi(
    app: &Aplikasi,
    organisasi: Uuid,
    mut ruang: Ruang,
    id: Uuid,
    nama: &str,
) -> Result<Response, Galat> {
    let b = ruang.satu_berkas(id).await?.ok_or(Galat::TidakDitemukan)?;
    // Sambungan database tidak ditahan selama menunggu penyimpanan.
    drop(ruang);
    let isi = app
        .gudang
        .baca(&letak_berkas(organisasi, b.id))
        .await
        .map_err(Galat::Berkas)?
        .ok_or(Galat::TidakDitemukan)?;
    let akhiran = b.jenis.rsplit('/').next().unwrap_or("bin");
    kirim_berkas(&b.jenis, &format!("{nama}.{akhiran}"), isi)
}

/// Periksa lalu simpan satu unggahan. Hak aksesnya harus sudah diperiksa pemanggil.
pub async fn simpan_unggahan(
    app: &Aplikasi,
    organisasi: Uuid,
    mut ruang: Ruang,
    pemilik: Pemilik,
    isi: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    if !app.gudang.aktif() {
        return Err(Galat::Bentrok(
            "Unggah berkas belum tersedia. Hubungi pemilik kos.",
        ));
    }
    let isi = isi.map_err(|_| Galat::Isian("berkas", "Berkasnya paling besar 4 MB."))?;
    let jenis = jenis_berkas(&isi).ok_or(Galat::Isian(
        "berkas",
        "Pakai foto JPEG, PNG, WebP, atau berkas PDF.",
    ))?;
    if ruang.berkas_bebas(pemilik).await?.len() >= BATAS_BEBAS {
        return Err(Galat::Bentrok(
            "Terlalu banyak berkas yang diunggah hari ini. Coba lagi besok.",
        ));
    }
    let id = Uuid::now_v7();
    let ukuran = i32::try_from(isi.len()).unwrap_or(i32::MAX);
    // Dicatat lebih dulu. Bila unggahannya gagal, pembersihan harian yang membuangnya.
    ruang.buat_berkas(id, pemilik, jenis, ukuran).await?;
    ruang.simpan().await?;
    app.gudang
        .simpan(&letak_berkas(organisasi, id), jenis, isi.to_vec())
        .await
        .map_err(Galat::Berkas)?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

/// Jenis berkas dari isinya. Nama dan jenis dari pengirim tidak dipercaya.
fn jenis_berkas(isi: &[u8]) -> Option<&'static str> {
    match isi {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("image/png"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("application/pdf"),
        _ => None,
    }
}

/// Hanya untuk spesifikasi: isi berkas apa adanya, bukan JSON.
#[derive(ToSchema)]
#[schema(value_type = String, format = Binary)]
#[expect(dead_code, reason = "tidak pernah dibuat, hanya menjelaskan bentuknya")]
pub struct IsiBerkas(Vec<u8>);

/// Properti yang boleh dilihat pengirim. Penghuni harus sedang tinggal di sana.
///
/// Hasilnya juga kamar milik penghuni itu. Kosong untuk owner dan penjaga.
pub async fn properti_saya(
    ruang: &mut Ruang,
    saya: &Anggota,
    properti: Uuid,
) -> Result<Vec<Uuid>, Galat> {
    if saya.peran == Peran::Penghuni {
        let milik: Vec<Uuid> = ruang
            .hunian(properti)
            .await?
            .iter()
            .filter(|h| h.keanggotaan_id == Some(saya.id))
            .map(|h| h.kamar_id)
            .collect();
        return if milik.is_empty() {
            Err(Galat::TidakDitemukan)
        } else {
            Ok(milik)
        };
    }
    ruang
        .bangunan(properti, saya.batas_properti())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok(Vec::new())
}

/// Unggah foto keluhan atau nota. ID yang dikembalikan disebut saat mengirim formulirnya.
#[utoipa::path(post, path = "/organisasi/{organisasi}/properti/{properti}/berkas", operation_id = "unggahBerkas",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)),
    request_body(content = IsiBerkas, content_type = "application/octet-stream", description = "JPEG, PNG, WebP, atau PDF, paling besar 4 MB"),
    responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn unggah(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    isi: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, properti) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    properti_saya(&mut ruang, &saya, properti).await?;
    simpan_unggahan(
        &app,
        saya.organisasi,
        ruang,
        Pemilik::Properti(properti),
        isi,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::jenis_berkas;

    #[test]
    fn jenis_dibaca_dari_isi() {
        assert_eq!(jenis_berkas(b"\xff\xd8\xff\xe0x"), Some("image/jpeg"));
        assert_eq!(jenis_berkas(b"\x89PNG\r\n\x1a\n"), Some("image/png"));
        assert_eq!(jenis_berkas(b"RIFF1234WEBPVP8 "), Some("image/webp"));
        assert_eq!(jenis_berkas(b"%PDF-1.7"), Some("application/pdf"));
        for lain in [&b""[..], b"<svg onload=alert(1)>", b"<html>", b"GIF89a"] {
            assert_eq!(jenis_berkas(lain), None);
        }
    }
}
