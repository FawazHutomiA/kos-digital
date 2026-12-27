//! Hak atas data pribadi: memperbaiki, meminta salinan, dan menghapus. Juga
//! penutupan usaha kos oleh owner-nya.

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{
        StatusCode,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE, SET_COOKIE},
    },
    response::{AppendHeaders, IntoResponse, Response},
};
use jiff::{ToSpan, civil::Date};
use kos_db::{
    akun,
    notifikasi::{Jenis, Kabar, Penerima, kabari_owner},
    penutupan::TUNGGU_HARI,
    pribadi::{self, HapusAkun, HapusPenghuni},
};
use kos_domain::akun::Identitas;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::{hash_sah, nama_sah},
    dua_langkah::{IsianBukti, IsianSandi, periksa_kata_sandi, periksa_kode},
    galat::IsiGalat,
    langganan::hari_ini,
    masuk::{self, Anggota, Isi, Jalur, Masuk},
    organisasi::OWNER,
};

// ── Akun sendiri ────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianProfil {
    nama: String,
    /// Salah satu dari email atau nomor HP harus terisi.
    #[schema(required = true)]
    email: Option<String>,
    #[schema(required = true)]
    nomor_hp: Option<String>,
    kata_sandi: String,
}

/// Isian kosong sama dengan tidak ada.
fn identitas(teks: Option<String>) -> Option<(String, Option<Identitas>)> {
    let teks = teks.filter(|t| !t.trim().is_empty())?;
    let baca = Identitas::baca(&teks);
    Some((teks, baca))
}

#[utoipa::path(put, path = "/akun", operation_id = "aturAkun", request_body = IsianProfil, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn atur_akun(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianProfil>,
) -> Result<StatusCode, Galat> {
    let nama = nama_sah("nama", &isian.nama)?;
    let email = match identitas(isian.email) {
        None => None,
        Some((_, Some(Identitas::Email(e)))) => Some(e),
        Some(_) => {
            return Err(Galat::Isian(
                "email",
                "Isi alamat email yang benar, misalnya nama@contoh.com.",
            ));
        }
    };
    let nomor_hp = match identitas(isian.nomor_hp) {
        None => None,
        Some((_, Some(Identitas::NomorHp(n)))) => Some(n),
        Some(_) => {
            return Err(Galat::Isian(
                "nomor_hp",
                "Isi nomor HP yang benar, misalnya 0812 3456 7890.",
            ));
        }
    };
    if email.is_none() && nomor_hp.is_none() {
        return Err(Galat::Isian(
            "email",
            "Isi email atau nomor HP, karena salah satunya dipakai untuk masuk.",
        ));
    }
    periksa_kata_sandi(&app, &saya, "kata_sandi", isian.kata_sandi).await?;
    let id = saya.pengguna.id;
    if akun::atur_profil(&app.pool, id, &nama, email.as_deref(), nomor_hp.as_deref()).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Galat::Bentrok(
            "Email atau nomor HP itu sudah dipakai akun lain.",
        ))
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianGantiSandi {
    kata_sandi_lama: String,
    kata_sandi: String,
}

/// Perangkat lain dikeluarkan. Perangkat ini tetap masuk.
#[utoipa::path(put, path = "/akun/kata-sandi", operation_id = "gantiKataSandi", request_body = IsianGantiSandi, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn ganti_kata_sandi(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianGantiSandi>,
) -> Result<StatusCode, Galat> {
    periksa_kata_sandi(&app, &saya, "kata_sandi_lama", isian.kata_sandi_lama).await?;
    let hash = hash_sah(isian.kata_sandi).await?;
    akun::ganti_kata_sandi(&app.pool, saya.pengguna.id, saya.sesi, &hash).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Semua data tentang akun ini, dalam satu file JSON.
#[utoipa::path(get, path = "/akun/salinan", operation_id = "salinanAkun", responses(
    (status = 200, description = "File JSON", content_type = "application/json"),
    (status = 401, body = IsiGalat),
))]
pub async fn salinan(State(app): State<Aplikasi>, saya: Masuk) -> Result<Response, Galat> {
    let isi = pribadi::salinan(&app.pool, saya.pengguna.id).await?;
    Response::builder()
        .header(CONTENT_TYPE, "application/json")
        .header(
            CONTENT_DISPOSITION,
            format!("attachment; filename=\"data-saya-{}.json\"", hari_ini()),
        )
        .body(Body::from(isi))
        .map_err(|e| Galat::Berkas(e.into()))
}

/// Hapus akun ini untuk selamanya.
#[utoipa::path(post, path = "/akun/hapus", operation_id = "hapusAkun", request_body = IsianBukti, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn hapus_akun(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianBukti>,
) -> Result<impl IntoResponse, Galat> {
    periksa_kata_sandi(&app, &saya, "kata_sandi", isian.kata_sandi).await?;
    periksa_kode(&app, saya.pengguna.id, isian.kode.as_deref()).await?;
    let diminta = match pribadi::hapus_akun(&app.pool, saya.pengguna.id).await? {
        HapusAkun::Berhasil(diminta) => diminta,
        HapusAkun::MasihOwner => {
            return Err(Galat::Bentrok(
                "Anda satu-satunya owner di sebuah kos. Tutup dulu kosnya di halaman Langganan, atau undang owner lain.",
            ));
        }
        HapusAkun::Admin => {
            return Err(Galat::Bentrok(
                "Akun ini admin platform. Cabut dulu haknya, lalu coba lagi.",
            ));
        }
    };
    for (organisasi, kontrak) in diminta {
        let kabar = Kabar {
            jenis: Jenis::DataPribadi,
            judul: "Seorang penghuni menghapus akunnya".into(),
            isi: "Ia meminta data pribadinya di kos Anda ikut dihapus. Buka untuk meninjaunya."
                .into(),
            tujuan: format!("/penghuni/{kontrak}"),
            kunci: Some(format!("hapus-data:{kontrak}")),
            pengumuman: None,
        };
        // Akunnya sudah terhapus, jadi kabar yang gagal tidak membatalkannya.
        // Permintaannya tetap terlihat di halaman penghuni itu.
        match kabari_owner(&app.pool, organisasi, &kabar).await {
            Ok(()) => app.kabarkan(organisasi).await,
            Err(sebab) => tracing::error!(%sebab, "kabar penghapusan tidak tersimpan"),
        }
    }
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(SET_COOKIE, masuk::cookie_hapus())]),
    ))
}

// ── Data penghuni ───────────────────────────────────────────────────────────

/// Kosongkan data pribadi penghuni yang sudah keluar.
#[utoipa::path(delete, path = "/organisasi/{organisasi}/penghuni/{penghuni}", operation_id = "hapusPenghuni",
    params(("organisasi" = Uuid, Path), ("penghuni" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn hapus_penghuni(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    match pribadi::hapus_penghuni(&app.pool, saya.organisasi, id, saya.pengguna.id).await? {
        HapusPenghuni::Berhasil => Ok(StatusCode::NO_CONTENT),
        HapusPenghuni::TidakAda => Err(Galat::TidakDitemukan),
        HapusPenghuni::MasihTinggal => Err(Galat::Bentrok(
            "Penghuni ini masih punya kontrak. Akhiri atau batalkan kontraknya dulu.",
        )),
    }
}

// ── Penutupan kos ───────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Penutupan {
    #[schema(value_type = String, format = Date)]
    pub hapus_pada: Date,
}

/// Jadwalkan penghapusan semua data kos ini.
#[utoipa::path(post, path = "/organisasi/{organisasi}/penutupan", operation_id = "tutupKos",
    params(("organisasi" = Uuid, Path)), request_body = IsianSandi, responses(
    (status = 200, body = Penutupan),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn tutup(
    State(app): State<Aplikasi>,
    saya: Anggota,
    pelaku: Masuk,
    Isi(isian): Isi<IsianSandi>,
) -> Result<Json<Penutupan>, Galat> {
    saya.wajib(OWNER)?;
    periksa_kata_sandi(&app, &pelaku, "kata_sandi", isian.kata_sandi).await?;
    let hapus_pada = hari_ini().saturating_add(TUNGGU_HARI.days());
    let mut ruang = saya.ruang(&app).await?;
    if !ruang.atur_penutupan(Some(hapus_pada)).await? {
        return Err(Galat::Bentrok("Penutupan kos ini sudah dijadwalkan."));
    }
    ruang.catat("kos_ditutup", &hapus_pada.to_string()).await?;
    let kabar = Kabar {
        jenis: Jenis::DataPribadi,
        judul: "Kos ini akan ditutup".into(),
        isi: format!(
            "{} menjadwalkan penghapusan semua data. Owner masih bisa membatalkannya di halaman Langganan.",
            pelaku.pengguna.nama
        ),
        tujuan: "/langganan".into(),
        kunci: None,
        pengumuman: None,
    };
    ruang.kabari(Penerima::Owner, &kabar).await?;
    ruang.simpan().await?;
    app.kabarkan(saya.organisasi).await;
    Ok(Json(Penutupan { hapus_pada }))
}

#[utoipa::path(delete, path = "/organisasi/{organisasi}/penutupan", operation_id = "batalTutupKos",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn batal_tutup(State(app): State<Aplikasi>, saya: Anggota) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    // Ditekan dua kali tetap berhasil.
    if ruang.atur_penutupan(None).await? {
        ruang.catat("penutupan_dibatalkan", "").await?;
    }
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}
