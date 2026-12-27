//! Mendaftar, masuk, keluar, sesi, undangan, dan kata sandi baru.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header::SET_COOKIE},
    response::{AppendHeaders, IntoResponse},
};
use jiff::{Timestamp, civil::Date};
use kos_db::{
    akun::{self, HasilTerima, Penerima, PeranDb},
    langganan, percobaan,
};
use kos_domain::{
    akun::{Identitas, Peran, baca_nama, kata_sandi_sah},
    langganan::{Keadaan, Langganan},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    dua_langkah::periksa_kode,
    galat::IsiGalat,
    langganan::hari_ini,
    masuk::{self, Isi, Jalur, Masuk},
    rahasia,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = Peran)]
pub enum PeranApi {
    Owner,
    Penjaga,
    Penghuni,
}

impl From<PeranDb> for PeranApi {
    fn from(p: PeranDb) -> Self {
        match p.0 {
            Peran::Owner => Self::Owner,
            Peran::Penjaga => Self::Penjaga,
            Peran::Penghuni => Self::Penghuni,
        }
    }
}

impl From<PeranApi> for Peran {
    fn from(p: PeranApi) -> Self {
        match p {
            PeranApi::Owner => Self::Owner,
            PeranApi::Penjaga => Self::Penjaga,
            PeranApi::Penghuni => Self::Penghuni,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Saya {
    pub id: Uuid,
    pub nama: String,
    #[schema(required = true)]
    pub email: Option<String>,
    #[schema(required = true)]
    pub nomor_hp: Option<String>,
    pub organisasi: Vec<OrganisasiSaya>,
    /// Bisa membuka konsol admin platform.
    pub admin: bool,
}

#[derive(Serialize, ToSchema)]
pub struct OrganisasiSaya {
    pub id: Uuid,
    pub nama: String,
    pub peran: PeranApi,
    /// Langganannya berakhir, jadi datanya hanya bisa dibaca.
    pub terkunci: bool,
    /// Dibuka sebagai admin platform dengan izin owner. Hanya untuk melihat.
    pub bantuan: bool,
    /// Hari semua datanya dihapus, bila owner sudah menutup kos ini.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub hapus_pada: Option<Date>,
}

#[derive(Serialize, ToSchema)]
pub struct Dibuat {
    pub id: Uuid,
}

const SALAH_IDENTITAS: &str = "Isi email atau nomor HP yang benar, misalnya 0812 3456 7890.";

pub fn nama_sah(kolom: &'static str, teks: &str) -> Result<String, Galat> {
    baca_nama(teks).ok_or(Galat::Isian(kolom, "Isi nama, paling panjang 100 huruf."))
}

pub async fn hash_sah(kata_sandi: String) -> Result<String, Galat> {
    if !kata_sandi_sah(&kata_sandi) {
        return Err(Galat::Isian(
            "kata_sandi",
            "Kata sandi harus 10 sampai 128 huruf.",
        ));
    }
    rahasia::hash(kata_sandi).await
}

/// Batasi pembuatan akun dan kata sandi dari satu alamat.
async fn batasi_alamat(app: &Aplikasi, header: &HeaderMap) -> Result<(), Galat> {
    let Some(ip) = masuk::alamat(header) else {
        return Ok(());
    };
    percobaan::catat(&app.pool, &[(rahasia::sidik(&format!("buat|{ip}")), 20)])
        .await?
        .map(|_| ())
        .ok_or(Galat::TerlaluSering)
}

async fn buka_sesi(
    app: &Aplikasi,
    header: &HeaderMap,
    pengguna: Uuid,
    dua_langkah: bool,
) -> Result<impl IntoResponse + use<>, Galat> {
    let (token, hash) = rahasia::token().map_err(Galat::KataSandi)?;
    let perangkat = masuk::perangkat(header);
    akun::buat_sesi(&app.pool, pengguna, &hash, &perangkat, dua_langkah).await?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(SET_COOKIE, masuk::cookie_baru(&token))]),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianDaftar {
    nama: String,
    email: String,
    kata_sandi: String,
    organisasi: String,
}

/// Owner membuat akun beserta organisasinya, lalu langsung masuk.
#[utoipa::path(post, path = "/auth/daftar", operation_id = "daftar", request_body = IsianDaftar, responses(
    (status = 204),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn daftar(
    State(app): State<Aplikasi>,
    header: HeaderMap,
    Isi(isian): Isi<IsianDaftar>,
) -> Result<impl IntoResponse, Galat> {
    let nama = nama_sah("nama", &isian.nama)?;
    let organisasi = nama_sah("organisasi", &isian.organisasi)?;
    let identitas = Identitas::baca(&isian.email)
        .filter(|i| i.email().is_some())
        .ok_or(Galat::Isian(
            "email",
            "Isi alamat email yang benar, misalnya nama@contoh.com.",
        ))?;
    batasi_alamat(&app, &header).await?;
    let hash = hash_sah(isian.kata_sandi).await?;
    let pengguna = akun::daftar(&app.pool, &nama, &identitas, &hash, &organisasi)
        .await?
        .ok_or(Galat::Bentrok("Email ini sudah terdaftar. Silakan masuk."))?;
    buka_sesi(&app, &header, pengguna, false).await
}

#[derive(Deserialize, ToSchema)]
pub struct IsianMasuk {
    /// Email atau nomor HP.
    identitas: String,
    kata_sandi: String,
    /// Kode autentikator atau kode cadangan, setelah API menjawab `kode_diperlukan`.
    kode: Option<String>,
}

#[utoipa::path(post, path = "/auth/masuk", operation_id = "masuk", request_body = IsianMasuk, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn masuk(
    State(app): State<Aplikasi>,
    header: HeaderMap,
    Isi(isian): Isi<IsianMasuk>,
) -> Result<impl IntoResponse, Galat> {
    let identitas = Identitas::baca(&isian.identitas).ok_or(Galat::MasukGagal)?;
    if !kata_sandi_sah(&isian.kata_sandi) {
        return Err(Galat::MasukGagal);
    }
    // Batas ketat per pasangan akun dan alamat, supaya orang lain tidak mudah
    // mengunci pemilik akun. Dua batas longgar menahan serangan yang menyebar.
    let ip = masuk::alamat(&header).unwrap_or("-");
    let akun_ini = identitas.teks();
    let mut kunci = vec![
        (rahasia::sidik(&format!("masuk|{akun_ini}|{ip}")), 5),
        (rahasia::sidik(&format!("akun|{akun_ini}")), 50),
    ];
    if masuk::alamat(&header).is_some() {
        kunci.push((rahasia::sidik(&format!("alamat|{ip}")), 30));
    }
    let tercatat = percobaan::catat(&app.pool, &kunci)
        .await?
        .ok_or(Galat::TerlaluSering)?;

    let (pengguna, hash) = akun::kata_sandi(&app.pool, &identitas).await?.unzip();
    let cocok = rahasia::cocok(isian.kata_sandi, hash).await?;
    let (Some(pengguna), true) = (pengguna, cocok) else {
        return Err(Galat::MasukGagal);
    };
    percobaan::hapus(&app.pool, &tercatat).await?;
    let dua_langkah = periksa_kode(&app, pengguna, isian.kode.as_deref()).await?;
    buka_sesi(&app, &header, pengguna, dua_langkah).await
}

#[utoipa::path(post, path = "/auth/keluar", operation_id = "keluar", responses(
    (status = 204),
    (status = 401, body = IsiGalat),
))]
pub async fn keluar(State(app): State<Aplikasi>, saya: Masuk) -> Result<impl IntoResponse, Galat> {
    akun::hapus_sesi(&app.pool, saya.pengguna.id, saya.sesi).await?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(SET_COOKIE, masuk::cookie_hapus())]),
    ))
}

#[utoipa::path(get, path = "/auth/saya", operation_id = "saya", responses(
    (status = 200, body = Saya),
    (status = 401, body = IsiGalat),
))]
pub async fn saya(State(app): State<Aplikasi>, saya: Masuk) -> Result<Json<Saya>, Galat> {
    let organisasi = akun::organisasi(&app.pool, saya.pengguna.id).await?;
    let mut organisasi: Vec<_> = organisasi
        .into_iter()
        .map(|o| OrganisasiSaya {
            id: o.id,
            nama: o.nama,
            peran: o.peran.into(),
            terkunci: Langganan::from(o.langganan).keadaan(hari_ini()) == Keadaan::Berakhir,
            bantuan: false,
            hapus_pada: o.hapus_pada,
        })
        .collect();
    let admin = langganan::admin(&app.pool, saya.pengguna.id).await?;
    // Tanpa verifikasi dua langkah, kosnya juga tidak bisa dibuka.
    if admin && saya.dua_langkah {
        for (id, nama) in langganan::kos_dibantu(&app.pool).await? {
            if organisasi.iter().all(|o| o.id != id) {
                organisasi.push(OrganisasiSaya {
                    id,
                    nama,
                    peran: PeranApi::Owner,
                    terkunci: false,
                    bantuan: true,
                    hapus_pada: None,
                });
            }
        }
    }
    Ok(Json(Saya {
        id: saya.pengguna.id,
        nama: saya.pengguna.nama,
        email: saya.pengguna.email,
        nomor_hp: saya.pengguna.nomor_hp,
        organisasi,
        admin,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct SesiAktif {
    pub id: Uuid,
    pub perangkat: String,
    /// Sesi yang sedang dipakai untuk membuka halaman ini.
    pub ini: bool,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
    #[schema(value_type = String, format = DateTime)]
    pub terakhir_dipakai: Timestamp,
}

#[utoipa::path(get, path = "/auth/sesi", operation_id = "daftarSesi", responses(
    (status = 200, body = [SesiAktif]),
    (status = 401, body = IsiGalat),
))]
pub async fn daftar_sesi(
    State(app): State<Aplikasi>,
    saya: Masuk,
) -> Result<Json<Vec<SesiAktif>>, Galat> {
    let sesi = akun::daftar_sesi(&app.pool, saya.pengguna.id).await?;
    Ok(Json(
        sesi.into_iter()
            .map(|s| SesiAktif {
                ini: s.id == saya.sesi,
                id: s.id,
                perangkat: s.perangkat,
                dibuat_pada: s.dibuat_pada,
                terakhir_dipakai: s.terakhir_dipakai,
            })
            .collect(),
    ))
}

#[utoipa::path(delete, path = "/auth/sesi/{sesi}", operation_id = "akhiriSesi",
    params(("sesi" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn akhiri_sesi(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Jalur(sesi): Jalur<Uuid>,
) -> Result<StatusCode, Galat> {
    if akun::hapus_sesi(&app.pool, saya.pengguna.id, sesi).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Galat::TidakDitemukan)
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianSandiBaru {
    token: String,
    kata_sandi: String,
}

/// Memakai tautan kata sandi baru. Semua sesi lama berakhir.
#[utoipa::path(post, path = "/auth/sandi-baru", operation_id = "sandiBaru", request_body = IsianSandiBaru, responses(
    (status = 204),
    (status = 410, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn sandi_baru(
    State(app): State<Aplikasi>,
    header: HeaderMap,
    Isi(isian): Isi<IsianSandiBaru>,
) -> Result<StatusCode, Galat> {
    batasi_alamat(&app, &header).await?;
    let hash = hash_sah(isian.kata_sandi).await?;
    if akun::sandi_baru(&app.pool, &rahasia::sidik(&isian.token), &hash).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Galat::TautanTidakBerlaku)
    }
}

// ── Undangan ────────────────────────────────────────────────────────────────
// Token dikirim di isi permintaan, bukan di alamat, supaya tidak masuk log.

#[derive(Deserialize, ToSchema)]
pub struct IsianToken {
    token: String,
}

#[derive(Serialize, ToSchema)]
pub struct IsiUndangan {
    pub organisasi: String,
    pub peran: PeranApi,
}

#[utoipa::path(post, path = "/undangan/periksa", operation_id = "periksaUndangan", request_body = IsianToken, responses(
    (status = 200, body = IsiUndangan),
    (status = 410, body = IsiGalat),
))]
pub async fn periksa_undangan(
    State(app): State<Aplikasi>,
    Isi(isian): Isi<IsianToken>,
) -> Result<Json<IsiUndangan>, Galat> {
    let u = akun::undangan(&app.pool, &rahasia::sidik(&isian.token))
        .await?
        .ok_or(Galat::TautanTidakBerlaku)?;
    Ok(Json(IsiUndangan {
        organisasi: u.organisasi,
        peran: u.peran.into(),
    }))
}

fn hasil_terima(hasil: HasilTerima) -> Result<Uuid, Galat> {
    match hasil {
        HasilTerima::Berhasil(pengguna) => Ok(pengguna),
        HasilTerima::TidakBerlaku => Err(Galat::TautanTidakBerlaku),
        HasilTerima::SudahAnggota => Err(Galat::Bentrok(
            "Anda sudah menjadi anggota di sini. Undangan ini belum terpakai.",
        )),
        HasilTerima::PenjagaPenuh => Err(Galat::BatasPaket(
            "Paket kos ini sudah tidak bisa menambah penjaga. Hubungi owner kosnya.",
        )),
        HasilTerima::Terkunci => Err(Galat::LanggananBerakhir),
        HasilTerima::SudahTerdaftar => Err(Galat::Bentrok(
            "Email atau nomor HP ini sudah punya akun. Masuk dulu, lalu buka lagi tautan undangannya.",
        )),
    }
}

/// Bergabung memakai akun yang sedang masuk.
#[utoipa::path(post, path = "/undangan/gabung", operation_id = "gabung", request_body = IsianToken, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 410, body = IsiGalat),
))]
pub async fn gabung(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianToken>,
) -> Result<StatusCode, Galat> {
    let hash = rahasia::sidik(&isian.token);
    let hasil = akun::terima_undangan(&app.pool, &hash, Penerima::Lama(saya.pengguna.id)).await?;
    hasil_terima(hasil)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianTerima {
    token: String,
    nama: String,
    /// Nomor HP atau email.
    identitas: String,
    kata_sandi: String,
}

/// Membuat akun baru dari undangan, lalu langsung masuk.
#[utoipa::path(post, path = "/undangan/terima", operation_id = "terimaUndangan", request_body = IsianTerima, responses(
    (status = 204),
    (status = 409, body = IsiGalat),
    (status = 410, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 429, body = IsiGalat),
))]
pub async fn terima_undangan(
    State(app): State<Aplikasi>,
    header: HeaderMap,
    Isi(isian): Isi<IsianTerima>,
) -> Result<impl IntoResponse, Galat> {
    let nama = nama_sah("nama", &isian.nama)?;
    let identitas =
        Identitas::baca(&isian.identitas).ok_or(Galat::Isian("identitas", SALAH_IDENTITAS))?;
    batasi_alamat(&app, &header).await?;
    let hash = hash_sah(isian.kata_sandi).await?;
    let penerima = Penerima::Baru {
        nama: &nama,
        identitas: &identitas,
        kata_sandi: &hash,
    };
    let hasil = akun::terima_undangan(&app.pool, &rahasia::sidik(&isian.token), penerima).await?;
    buka_sesi(&app, &header, hasil_terima(hasil)?, false).await
}
