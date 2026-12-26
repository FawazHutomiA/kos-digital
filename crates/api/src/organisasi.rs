//! Isi satu organisasi. Setiap rute memeriksa peran lebih dulu, lalu membaca
//! data lewat `Ruang` yang disaring PostgreSQL.

use axum::{Json, extract::State, http::StatusCode};
use jiff::Timestamp;
use kos_db::{akun, akun::PeranDb, ruang::Ruang};
use kos_domain::akun::Peran;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::{Dibuat, PeranApi, nama_sah},
    galat::IsiGalat,
    masuk::{Anggota, Isi, Jalur, Masuk},
    rahasia,
};

const OWNER: &[Peran] = &[Peran::Owner];
const PENGELOLA: &[Peran] = &[Peran::Owner, Peran::Penjaga];

#[derive(Deserialize, ToSchema)]
pub struct IsianNama {
    nama: String,
}

/// Pengguna yang sudah punya akun membuka organisasi baru sebagai owner.
#[utoipa::path(post, path = "/organisasi", operation_id = "buatOrganisasi", request_body = IsianNama, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianNama>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let nama = nama_sah("nama", &isian.nama)?;
    let id = akun::buat_organisasi(&app.pool, saya.pengguna.id, &nama).await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

// ── Properti ────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Properti {
    pub id: Uuid,
    pub nama: String,
}

/// Owner melihat semua properti, peran lain hanya yang ditugaskan kepadanya.
#[utoipa::path(get, path = "/organisasi/{organisasi}/properti", operation_id = "daftarProperti",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [Properti]),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_properti(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<Properti>>, Galat> {
    let daftar = saya
        .ruang(&app)
        .await?
        .properti(saya.batas_properti())
        .await?;
    Ok(Json(
        daftar
            .into_iter()
            .map(|p| Properti {
                id: p.id,
                nama: p.nama,
            })
            .collect(),
    ))
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/properti", operation_id = "buatProperti",
    params(("organisasi" = Uuid, Path)), request_body = IsianNama, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat_properti(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianNama>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    saya.wajib(OWNER)?;
    let nama = nama_sah("nama", &isian.nama)?;
    let mut ruang = saya.ruang(&app).await?;
    let id = ruang.buat_properti(&nama).await.map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Galat::Bentrok("Sudah ada properti dengan nama ini.")
        }
        _ => e.into(),
    })?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

/// Tolak properti yang tidak ada, milik organisasi lain, atau di luar tugas pelaku.
async fn periksa_properti(
    ruang: &mut Ruang,
    saya: &Anggota,
    diminta: &[Uuid],
) -> Result<(), Galat> {
    let boleh = ruang.properti(saya.batas_properti()).await?;
    if diminta.iter().all(|id| boleh.iter().any(|p| p.id == *id)) {
        Ok(())
    } else {
        Err(Galat::TidakDitemukan)
    }
}

// ── Anggota ─────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct AnggotaOrganisasi {
    pub id: Uuid,
    pub nama: String,
    #[schema(required = true)]
    pub email: Option<String>,
    #[schema(required = true)]
    pub nomor_hp: Option<String>,
    pub peran: PeranApi,
    /// Penjaga boleh melihat nominal tagihan.
    pub lihat_nominal: bool,
    /// ID properti yang ditugaskan. Kosong untuk owner, karena ia melihat semuanya.
    pub properti: Vec<Uuid>,
    /// Akun yang sedang membuka daftar ini.
    pub saya: bool,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/anggota", operation_id = "daftarAnggota",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [AnggotaOrganisasi]),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_anggota(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<AnggotaOrganisasi>>, Galat> {
    saya.wajib(OWNER)?;
    let daftar = saya.ruang(&app).await?.anggota().await?;
    Ok(Json(
        daftar
            .into_iter()
            .map(|a| AnggotaOrganisasi {
                saya: a.pengguna_id == saya.pengguna.id,
                id: a.id,
                nama: a.nama,
                email: a.email,
                nomor_hp: a.nomor_hp,
                peran: a.peran.into(),
                lihat_nominal: a.lihat_nominal,
                properti: a.properti,
            })
            .collect(),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianAnggota {
    properti: Vec<Uuid>,
    lihat_nominal: bool,
}

/// Atur properti tugas dan izin melihat nominal.
#[utoipa::path(put, path = "/organisasi/{organisasi}/anggota/{anggota}", operation_id = "aturAnggota",
    params(("organisasi" = Uuid, Path), ("anggota" = Uuid, Path)), request_body = IsianAnggota, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_anggota(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianAnggota>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (_, nama, peran) = ruang.satu_anggota(id).await?.ok_or(Galat::TidakDitemukan)?;
    if peran.0 == Peran::Owner {
        return Err(Galat::Isian(
            "properti",
            "Owner selalu bisa membuka semua properti.",
        ));
    }
    if isian.lihat_nominal && peran.0 != Peran::Penjaga {
        return Err(Galat::Isian(
            "lihat_nominal",
            "Izin ini hanya untuk penjaga.",
        ));
    }
    periksa_properti(&mut ruang, &saya, &isian.properti).await?;
    ruang
        .atur_anggota(id, &isian.properti, isian.lihat_nominal)
        .await?;
    ruang.catat("anggota_diatur", &nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cabut akses. Semua sesi orang itu langsung berakhir.
#[utoipa::path(delete, path = "/organisasi/{organisasi}/anggota/{anggota}", operation_id = "cabutAnggota",
    params(("organisasi" = Uuid, Path), ("anggota" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn cabut_anggota(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    if id == saya.id {
        return Err(Galat::Bentrok(
            "Anda tidak bisa mencabut akses Anda sendiri.",
        ));
    }
    let mut ruang = saya.ruang(&app).await?;
    // Dua owner yang saling mencabut pada saat yang sama tidak boleh berhasil
    // keduanya, karena organisasinya akan kehilangan owner.
    if !ruang.kunci_owner().await?.contains(&saya.id) {
        return Err(Galat::TidakDitemukan);
    }
    let (pengguna, nama, _) = ruang.satu_anggota(id).await?.ok_or(Galat::TidakDitemukan)?;
    ruang.cabut_anggota(id, pengguna).await?;
    ruang.catat("akses_dicabut", &nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
pub struct TautanBaru {
    /// Hanya ditampilkan sekali. Yang disimpan di database adalah hash-nya.
    pub token: String,
}

/// Tautan kata sandi baru untuk anggota yang lupa. Berlaku satu hari.
#[utoipa::path(post, path = "/organisasi/{organisasi}/anggota/{anggota}/tautan-sandi", operation_id = "buatTautanSandi",
    params(("organisasi" = Uuid, Path), ("anggota" = Uuid, Path)), responses(
    (status = 201, body = TautanBaru),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn buat_tautan_sandi(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<(StatusCode, Json<TautanBaru>), Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (pengguna, nama, _) = ruang.satu_anggota(id).await?.ok_or(Galat::TidakDitemukan)?;
    let (token, hash) = rahasia::token().map_err(Galat::KataSandi)?;
    if !ruang.buat_tautan_sandi(pengguna, &hash).await? {
        return Err(Galat::Bentrok(
            "Kata sandi akun ini tidak bisa dibuatkan dari sini, karena ia owner atau juga dipakai di organisasi lain.",
        ));
    }
    ruang.catat("tautan_sandi_dibuat", &nama).await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(TautanBaru { token })))
}

// ── Undangan ────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Undangan {
    pub id: Uuid,
    pub peran: PeranApi,
    pub pengundang: String,
    /// Nama properti tugasnya nanti.
    pub properti: Vec<String>,
    #[schema(value_type = String, format = DateTime)]
    pub kedaluwarsa: Timestamp,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/undangan", operation_id = "daftarUndangan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [Undangan]),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_undangan(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<Undangan>>, Galat> {
    saya.wajib(PENGELOLA)?;
    let daftar = saya
        .ruang(&app)
        .await?
        .undangan(saya.batas_undangan())
        .await?;
    Ok(Json(
        daftar
            .into_iter()
            .map(|u| Undangan {
                id: u.id,
                peran: u.peran.into(),
                pengundang: u.pengundang,
                properti: u.properti,
                kedaluwarsa: u.kedaluwarsa,
            })
            .collect(),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianUndangan {
    peran: PeranApi,
    properti: Vec<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct UndanganBaru {
    pub id: Uuid,
    /// Hanya ditampilkan sekali. Yang disimpan di database adalah hash-nya.
    pub token: String,
    #[schema(value_type = String, format = DateTime)]
    pub kedaluwarsa: Timestamp,
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/undangan", operation_id = "buatUndangan",
    params(("organisasi" = Uuid, Path)), request_body = IsianUndangan, responses(
    (status = 201, body = UndanganBaru),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat_undangan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianUndangan>,
) -> Result<(StatusCode, Json<UndanganBaru>), Galat> {
    let peran: Peran = isian.peran.into();
    if !saya.peran.boleh_mengundang(peran) {
        return Err(Galat::TidakDiizinkan);
    }
    let salah = match peran {
        Peran::Owner if !isian.properti.is_empty() => {
            Some("Owner selalu bisa membuka semua properti.")
        }
        Peran::Penghuni if isian.properti.len() != 1 => {
            Some("Pilih satu properti tempat penghuni tinggal.")
        }
        _ => None,
    };
    if let Some(pesan) = salah {
        return Err(Galat::Isian("properti", pesan));
    }
    let mut ruang = saya.ruang(&app).await?;
    periksa_properti(&mut ruang, &saya, &isian.properti).await?;
    let (token, hash) = rahasia::token().map_err(Galat::KataSandi)?;
    let (id, kedaluwarsa) = ruang
        .buat_undangan(PeranDb(peran), &isian.properti, &hash)
        .await?;
    ruang.simpan().await?;
    Ok((
        StatusCode::CREATED,
        Json(UndanganBaru {
            id,
            token,
            kedaluwarsa,
        }),
    ))
}

#[utoipa::path(delete, path = "/organisasi/{organisasi}/undangan/{undangan}", operation_id = "batalkanUndangan",
    params(("organisasi" = Uuid, Path), ("undangan" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn batalkan_undangan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    if !ruang.batalkan_undangan(id, saya.batas_undangan()).await? {
        return Err(Galat::TidakDitemukan);
    }
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Riwayat ─────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Catatan {
    pub id: Uuid,
    pub pelaku: String,
    /// Kode tetap, misalnya `akses_dicabut`.
    pub aksi: String,
    pub sasaran: String,
    #[schema(value_type = String, format = DateTime)]
    pub waktu: Timestamp,
}

/// Seratus perubahan terakhir di organisasi ini.
#[utoipa::path(get, path = "/organisasi/{organisasi}/riwayat", operation_id = "riwayat",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [Catatan]),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn riwayat(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<Catatan>>, Galat> {
    saya.wajib(OWNER)?;
    let daftar = saya.ruang(&app).await?.riwayat().await?;
    Ok(Json(
        daftar
            .into_iter()
            .map(|c| Catatan {
                id: c.id,
                pelaku: c.pelaku,
                aksi: c.aksi,
                sasaran: c.sasaran,
                waktu: c.waktu,
            })
            .collect(),
    ))
}
