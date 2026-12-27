//! Verifikasi dua langkah dengan aplikasi autentikator, dan pembuktian ulang
//! sebelum tindakan yang berbahaya.

use anyhow::anyhow;
use axum::{Json, extract::State, http::StatusCode};
use jiff::Timestamp;
use kos_db::{akun, dua_langkah, langganan, percobaan};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    galat::IsiGalat,
    masuk::{Isi, Masuk},
    rahasia, totp,
};

const JUMLAH_CADANGAN: usize = 10;
/// 80 bit, jadi hash biasa sudah cukup.
const BYTE_CADANGAN: usize = 10;
const KODE_SALAH: Galat = Galat::Isian(
    "kode",
    "Kode salah atau sudah dipakai. Tunggu kode berikutnya, lalu coba lagi.",
);

fn acak<const N: usize>() -> Result<[u8; N], Galat> {
    let mut isi = [0u8; N];
    getrandom::fill(&mut isi).map_err(|e| Galat::KataSandi(anyhow!("sumber acak gagal: {e}")))?;
    Ok(isi)
}

/// Spasi dan tanda hubung hanya untuk memudahkan membaca.
fn rapikan(kode: &str) -> String {
    kode.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Periksa kode bila akun ini memakainya. Hasilnya benar bila kodenya diperiksa.
pub async fn periksa_kode(
    app: &Aplikasi,
    pengguna: Uuid,
    kode: Option<&str>,
) -> Result<bool, Galat> {
    let Some(d) = dua_langkah::baca(&app.pool, pengguna)
        .await?
        .filter(|d| d.aktif)
    else {
        return Ok(false);
    };
    let kode = kode.map(rapikan).unwrap_or_default();
    if kode.is_empty() {
        return Err(Galat::PerluKode);
    }
    let kunci = [(rahasia::sidik(&format!("kode|{pengguna}")), 5)];
    let tercatat = percobaan::catat(&app.pool, &kunci)
        .await?
        .ok_or(Galat::TerlaluSering)?;
    let sah = match totp::cocok(&d.rahasia, &kode, Timestamp::now().as_second()) {
        Some(langkah) => dua_langkah::pakai_langkah(&app.pool, pengguna, langkah).await?,
        None => dua_langkah::pakai_cadangan(&app.pool, pengguna, &rahasia::sidik(&kode)).await?,
    };
    if !sah {
        return Err(KODE_SALAH);
    }
    percobaan::hapus(&app.pool, &tercatat).await?;
    Ok(true)
}

/// Sesi yang terbuka saja tidak cukup untuk mengubah atau menghapus akun, karena
/// HP yang tertinggal juga punya sesi.
pub async fn periksa_kata_sandi(
    app: &Aplikasi,
    saya: &Masuk,
    kolom: &'static str,
    kata_sandi: String,
) -> Result<(), Galat> {
    let kunci = [(rahasia::sidik(&format!("sandi|{}", saya.pengguna.id)), 10)];
    let tercatat = percobaan::catat(&app.pool, &kunci)
        .await?
        .ok_or(Galat::TerlaluSering)?;
    let hash = akun::hash_kata_sandi(&app.pool, saya.pengguna.id).await?;
    if !rahasia::cocok(kata_sandi, Some(hash)).await? {
        return Err(Galat::Isian(kolom, "Kata sandi salah."));
    }
    percobaan::hapus(&app.pool, &tercatat).await?;
    Ok(())
}

#[derive(Serialize, ToSchema)]
pub struct DuaLangkah {
    pub aktif: bool,
    /// Kode cadangan yang belum dipakai.
    pub kode_cadangan: i64,
    /// Akun admin platform tidak bisa mematikannya.
    pub wajib: bool,
}

#[utoipa::path(get, path = "/akun/dua-langkah", operation_id = "bukaDuaLangkah", responses(
    (status = 200, body = DuaLangkah),
    (status = 401, body = IsiGalat),
))]
pub async fn buka(State(app): State<Aplikasi>, saya: Masuk) -> Result<Json<DuaLangkah>, Galat> {
    let d = dua_langkah::baca(&app.pool, saya.pengguna.id).await?;
    Ok(Json(DuaLangkah {
        aktif: d.as_ref().is_some_and(|d| d.aktif),
        kode_cadangan: d.map_or(0, |d| d.sisa),
        wajib: langganan::admin(&app.pool, saya.pengguna.id).await?,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianSandi {
    pub kata_sandi: String,
}

#[derive(Serialize, ToSchema)]
pub struct RahasiaDuaLangkah {
    /// Untuk diketik bila kode QR-nya tidak bisa dipindai.
    pub rahasia: String,
    /// Isi kode QR.
    pub alamat: String,
}

/// Mulai menyalakan. Belum berlaku sampai kode pertamanya dibuktikan.
#[utoipa::path(post, path = "/akun/dua-langkah", operation_id = "siapkanDuaLangkah", request_body = IsianSandi, responses(
    (status = 200, body = RahasiaDuaLangkah),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn siapkan(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianSandi>,
) -> Result<Json<RahasiaDuaLangkah>, Galat> {
    periksa_kata_sandi(&app, &saya, "kata_sandi", isian.kata_sandi).await?;
    let baru: [u8; totp::PANJANG_RAHASIA] = acak()?;
    if !dua_langkah::siapkan(&app.pool, saya.pengguna.id, &baru).await? {
        return Err(Galat::Bentrok("Verifikasi dua langkah sudah menyala."));
    }
    let p = saya.pengguna;
    let akun = p.email.or(p.nomor_hp).unwrap_or(p.nama);
    Ok(Json(RahasiaDuaLangkah {
        rahasia: totp::base32(&baru),
        alamat: totp::alamat(&baru, &akun),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianKode {
    kode: String,
}

#[derive(Serialize, ToSchema)]
pub struct KodeCadangan {
    /// Hanya ditampilkan sekali. Yang disimpan di database adalah hash-nya.
    pub kode: Vec<String>,
}

/// Buktikan kode pertama. Setelah ini perangkat lain dikeluarkan.
#[utoipa::path(post, path = "/akun/dua-langkah/aktifkan", operation_id = "aktifkanDuaLangkah", request_body = IsianKode, responses(
    (status = 200, body = KodeCadangan),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn aktifkan(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianKode>,
) -> Result<Json<KodeCadangan>, Galat> {
    const SUDAH: Galat = Galat::Bentrok("Muat ulang halaman, lalu ulangi dari awal.");
    let id = saya.pengguna.id;
    let d = dua_langkah::baca(&app.pool, id)
        .await?
        .filter(|d| !d.aktif)
        .ok_or(SUDAH)?;
    let kunci = [(rahasia::sidik(&format!("kode|{id}")), 5)];
    let tercatat = percobaan::catat(&app.pool, &kunci)
        .await?
        .ok_or(Galat::TerlaluSering)?;
    let kini = Timestamp::now().as_second();
    let langkah = totp::cocok(&d.rahasia, &rapikan(&isian.kode), kini).ok_or(Galat::Isian(
        "kode",
        "Kode salah. Pastikan jam di HP Anda diatur otomatis, lalu coba kode yang baru.",
    ))?;
    let mut kode = Vec::with_capacity(JUMLAH_CADANGAN);
    for _ in 0..JUMLAH_CADANGAN {
        kode.push(totp::base32(&acak::<BYTE_CADANGAN>()?));
    }
    let hash: Vec<_> = kode.iter().map(|k| rahasia::sidik(k)).collect();
    if !dua_langkah::aktifkan(&app.pool, id, saya.sesi, &d.rahasia, langkah, &hash).await? {
        return Err(SUDAH);
    }
    percobaan::hapus(&app.pool, &tercatat).await?;
    // Empat huruf sekali, supaya mudah disalin dengan tangan.
    let kode = kode
        .iter()
        .map(|k| {
            let huruf: Vec<char> = k.chars().collect();
            let bagian: Vec<String> = huruf.chunks(4).map(|b| b.iter().collect()).collect();
            bagian.join("-")
        })
        .collect();
    Ok(Json(KodeCadangan { kode }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBukti {
    pub kata_sandi: String,
    /// Wajib bila verifikasi dua langkah menyala.
    #[schema(required = true)]
    pub kode: Option<String>,
}

#[utoipa::path(post, path = "/akun/dua-langkah/matikan", operation_id = "matikanDuaLangkah", request_body = IsianBukti, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn matikan(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianBukti>,
) -> Result<StatusCode, Galat> {
    if langganan::admin(&app.pool, saya.pengguna.id).await? {
        return Err(Galat::Bentrok(
            "Akun admin platform wajib memakai verifikasi dua langkah.",
        ));
    }
    periksa_kata_sandi(&app, &saya, "kata_sandi", isian.kata_sandi).await?;
    periksa_kode(&app, saya.pengguna.id, isian.kode.as_deref()).await?;
    dua_langkah::matikan(&app.pool, saya.pengguna.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
