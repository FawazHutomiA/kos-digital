//! Kotak masuk, pengumuman, dan pengaturan pemberitahuan.

use axum::{Json, extract::State, http::StatusCode};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::Timestamp;
use kos_db::{
    kos::Bangunan,
    notifikasi::{self as db, Jenis, Kabar, Langganan, Penerima},
};
use kos_domain::{
    akun::Peran,
    notifikasi::{JAM_AKHIR, JAM_AWAL, PILIHAN_HARI},
};
use kos_kabar::{Hasil, kunci_browser_sah};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::Dibuat,
    galat::IsiGalat,
    kontrak::keterangan_sah,
    masuk::{Anggota, Isi, Jalur, Masuk},
    organisasi::{OWNER, PENGELOLA},
    perawatan::cerita,
};

/// Kabar yang tidak perlu dijaga dari pengulangan, karena perubahannya sendiri
/// hanya terjadi sekali.
pub fn kabar(jenis: Jenis, judul: String, isi: &str, tujuan: String) -> Kabar {
    Kabar {
        jenis,
        judul,
        isi: isi.to_owned(),
        tujuan,
        kunci: None,
        pengumuman: None,
    }
}

// ── Kotak masuk ─────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisNotifikasi {
    Tagihan,
    Pembayaran,
    Keluhan,
    Pengumuman,
    Langganan,
    DataPribadi,
}

impl From<Jenis> for JenisNotifikasi {
    fn from(j: Jenis) -> Self {
        match j {
            Jenis::Tagihan => Self::Tagihan,
            Jenis::Pembayaran => Self::Pembayaran,
            Jenis::Keluhan => Self::Keluhan,
            Jenis::Pengumuman => Self::Pengumuman,
            Jenis::Langganan => Self::Langganan,
            Jenis::DataPribadi => Self::DataPribadi,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Notifikasi {
    pub id: Uuid,
    pub jenis: JenisNotifikasi,
    pub judul: String,
    pub isi: String,
    /// Halaman di dalam kos ini, misalnya `/tagihan`.
    pub tujuan: String,
    pub dibaca: bool,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
}

#[derive(Serialize, ToSchema)]
pub struct KotakMasuk {
    pub belum_dibaca: i64,
    /// Paling banyak 100, yang terbaru lebih dulu.
    pub notifikasi: Vec<Notifikasi>,
}

/// Kabar untuk akun ini saja, apa pun perannya.
#[utoipa::path(get, path = "/organisasi/{organisasi}/notifikasi", operation_id = "kotakMasuk",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = KotakMasuk),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn kotak_masuk(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<KotakMasuk>, Galat> {
    let mut ruang = saya.ruang(&app).await?;
    Ok(Json(KotakMasuk {
        belum_dibaca: ruang.belum_dibaca().await?,
        notifikasi: ruang
            .kotak_masuk()
            .await?
            .into_iter()
            .map(|n| Notifikasi {
                id: n.id,
                jenis: n.jenis.into(),
                judul: n.judul,
                isi: n.isi,
                tujuan: n.tujuan,
                dibaca: n.dibaca,
                dibuat_pada: n.dibuat_pada,
            })
            .collect(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianDibaca {
    /// Halaman yang dibuka, sama seperti `tujuan` kabarnya. Kosong berarti semuanya.
    #[schema(required = true)]
    tujuan: Option<String>,
}

/// Kabar dianggap dibaca saat halaman tujuannya dibuka, lewat jalan mana pun.
#[utoipa::path(post, path = "/organisasi/{organisasi}/notifikasi/dibaca", operation_id = "tandaiDibaca",
    params(("organisasi" = Uuid, Path)), request_body = IsianDibaca, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn baca(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianDibaca>,
) -> Result<StatusCode, Galat> {
    let mut ruang = saya.ruang(&app).await?;
    ruang.tandai_dibaca(isian.tujuan.as_deref()).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Pengumuman ──────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Pengumuman {
    pub id: Uuid,
    pub properti: Uuid,
    pub nama_properti: String,
    pub judul: String,
    pub isi: String,
    pub pembuat: String,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
    /// Penghuni berakun yang dikirimi. Kosong untuk penghuni.
    #[schema(required = true)]
    pub penerima: Option<i64>,
    #[schema(required = true)]
    pub dibaca: Option<i64>,
    pub bisa_ditarik: bool,
}

/// Owner menarik semuanya. Penjaga hanya buatannya sendiri.
fn boleh_tarik(saya: &Anggota, pembuat: Uuid) -> bool {
    match saya.peran {
        Peran::Owner => true,
        Peran::Penjaga => pembuat == saya.pengguna.id,
        Peran::Penghuni => false,
    }
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/pengumuman", operation_id = "daftarPengumuman",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [Pengumuman]),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_pengumuman(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<Pengumuman>>, Galat> {
    let pengelola = saya.peran != Peran::Penghuni;
    let daftar = saya
        .ruang(&app)
        .await?
        .daftar_pengumuman(saya.lingkup())
        .await?;
    Ok(Json(
        daftar
            .into_iter()
            .map(|p| Pengumuman {
                bisa_ditarik: boleh_tarik(&saya, p.pembuat_id),
                id: p.id,
                properti: p.properti_id,
                nama_properti: p.nama_properti,
                judul: p.judul,
                isi: p.isi,
                pembuat: p.pembuat,
                dibuat_pada: p.dibuat_pada,
                penerima: pengelola.then_some(p.penerima),
                dibaca: pengelola.then_some(p.dibaca),
            })
            .collect(),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPengumuman {
    /// Dibuat sekali per formulir. Kiriman ulang tidak diumumkan lagi.
    kunci: Uuid,
    properti: Uuid,
    judul: String,
    isi: String,
}

/// Umumkan ke semua penghuni satu properti.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pengumuman", operation_id = "buatPengumuman",
    params(("organisasi" = Uuid, Path)), request_body = IsianPengumuman, responses(
    (status = 201, body = Dibuat, description = "Juga untuk kunci yang sudah pernah dipakai"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn umumkan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianPengumuman>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .bangunan(isian.properti, saya.batas_properti())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    // Kiriman yang bersamaan menjadi bergiliran.
    let b: Bangunan = ruang
        .kunci_bangunan(isian.properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if let Some((id, pembuat, properti)) = ruang.pengumuman_berkunci(isian.kunci).await? {
        return if pembuat == saya.pengguna.id && properti == isian.properti {
            Ok((StatusCode::CREATED, Json(Dibuat { id })))
        } else {
            Err(Galat::Bentrok(
                "Ini sudah diumumkan. Muat ulang halaman untuk melihatnya.",
            ))
        };
    }
    let judul = keterangan_sah("judul", &isian.judul, 100)?;
    let isi =
        cerita("isi", &isian.isi, 1000)?.ok_or(Galat::Isian("isi", "Tulis pengumumannya."))?;
    let id = ruang
        .buat_pengumuman(b.id, isian.kunci, &judul, &isi)
        .await?;
    let kabar = Kabar {
        kunci: Some(format!("pengumuman:{id}")),
        pengumuman: Some(id),
        ..kabar(Jenis::Pengumuman, judul.clone(), &isi, "/pengumuman".into())
    };
    ruang
        .kabari(Penerima::PenghuniProperti(b.id), &kabar)
        .await?;
    ruang
        .catat("pengumuman_dibuat", &format!("{judul} di {}", b.nama))
        .await?;
    ruang.simpan().await?;
    app.kabarkan(saya.organisasi).await;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

/// Pengumuman yang ditarik hilang dari halaman dan kotak masuk penghuni.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pengumuman/{pengumuman}/tarik", operation_id = "tarikPengumuman",
    params(("organisasi" = Uuid, Path), ("pengumuman" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn tarik(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let p = ruang
        .daftar_pengumuman(saya.lingkup())
        .await?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(Galat::TidakDitemukan)?;
    if !boleh_tarik(&saya, p.pembuat_id) {
        return Err(Galat::TidakDiizinkan);
    }
    ruang.tarik_pengumuman(id).await?;
    ruang
        .catat(
            "pengumuman_ditarik",
            &format!("{} di {}", p.judul, p.nama_properti),
        )
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Jadwal pengingat di properti ────────────────────────────────────────────

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Pengingat {
    /// Dihitung dari jatuh tempo, negatif berarti sebelumnya. Kosong berarti
    /// tanpa pengingat. Pilihannya -14, -7, -3, -1, 0, 1, 3, 7, dan 14.
    pub hari: Vec<i16>,
    /// Jam di lokasi kos, 6 sampai 20.
    pub jam: i16,
}

#[utoipa::path(put, path = "/organisasi/{organisasi}/properti/{properti}/pengingat", operation_id = "aturPengingat",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = Pengingat, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_pengingat(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(mut isian): Isi<Pengingat>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if !isian.hari.iter().all(|h| PILIHAN_HARI.contains(h)) {
        return Err(Galat::Isian("hari", "Pilih hari dari daftar."));
    }
    if !(JAM_AWAL..=JAM_AKHIR).contains(&isian.jam) {
        return Err(Galat::Isian("jam", "Pilih jam 6 sampai 20."));
    }
    isian.hari.sort_unstable();
    isian.hari.dedup();
    ruang.atur_pengingat(id, &isian.hari, isian.jam).await?;
    ruang.catat("pengingat_diubah", &b.nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Pengaturan akun dan perangkat ───────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct PengaturanKabar {
    /// Kunci publik server untuk mendaftarkan browser.
    pub kunci_push: String,
    /// Alamat push yang terdaftar untuk perangkat ini. Browser membandingkannya
    /// dengan langganannya sendiri.
    #[schema(required = true)]
    pub push: Option<String>,
    /// Email sudah disiapkan di server.
    pub email_aktif: bool,
    pub kabar_email: bool,
}

#[utoipa::path(get, path = "/akun/notifikasi", operation_id = "pengaturanKabar", responses(
    (status = 200, body = PengaturanKabar),
    (status = 401, body = IsiGalat),
))]
pub async fn pengaturan(
    State(app): State<Aplikasi>,
    saya: Masuk,
) -> Result<Json<PengaturanKabar>, Galat> {
    let (_, publik) = kos_worker::kunci_push(&app.pool)
        .await
        .map_err(Galat::Kabar)?;
    Ok(Json(PengaturanKabar {
        kunci_push: URL_SAFE_NO_PAD.encode(publik),
        push: db::langganan_sesi(&app.pool, saya.sesi)
            .await?
            .map(|l| l.alamat),
        email_aktif: app.pengirim.email_aktif(),
        kabar_email: db::kabar_email(&app.pool, saya.pengguna.id).await?,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianKabar {
    /// Kirim email bila pemberitahuan tidak sampai ke perangkat.
    kabar_email: bool,
}

#[utoipa::path(put, path = "/akun/notifikasi", operation_id = "aturKabar", request_body = IsianKabar, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
))]
pub async fn atur(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianKabar>,
) -> Result<StatusCode, Galat> {
    db::atur_kabar_email(&app.pool, saya.pengguna.id, isian.kabar_email).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Isi `PushSubscription` dari browser.
#[derive(Deserialize, ToSchema)]
pub struct IsianPush {
    alamat: String,
    p256dh: String,
    auth: String,
}

/// Nyalakan push untuk perangkat ini. Berhenti sendiri saat perangkatnya keluar.
#[utoipa::path(put, path = "/akun/push", operation_id = "nyalakanPush", request_body = IsianPush, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn nyalakan(
    State(app): State<Aplikasi>,
    saya: Masuk,
    Isi(isian): Isi<IsianPush>,
) -> Result<StatusCode, Galat> {
    let kunci = |teks: &str| {
        URL_SAFE_NO_PAD
            .decode(teks.trim_end_matches('='))
            .unwrap_or_default()
    };
    let l = Langganan {
        p256dh: kunci(&isian.p256dh),
        auth: kunci(&isian.auth),
        alamat: isian.alamat,
    };
    if l.alamat.len() > 2000
        || l.auth.len() != 16
        || !kunci_browser_sah(&l.p256dh)
        || !app.pengirim.alamat_push_sah(&l.alamat)
    {
        return Err(Galat::Isian(
            "alamat",
            "Layanan pemberitahuan browser ini belum didukung. Coba Chrome, Safari, Edge, atau Firefox.",
        ));
    }
    db::simpan_langganan(&app.pool, saya.sesi, saya.pengguna.id, &l).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/akun/push", operation_id = "matikanPush", responses(
    (status = 204),
    (status = 401, body = IsiGalat),
))]
pub async fn matikan(State(app): State<Aplikasi>, saya: Masuk) -> Result<StatusCode, Galat> {
    db::hapus_langganan_sesi(&app.pool, saya.sesi).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Kirim pesan percobaan ke perangkat ini.
#[utoipa::path(post, path = "/akun/push/coba", operation_id = "cobaPush", responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn coba(State(app): State<Aplikasi>, saya: Masuk) -> Result<StatusCode, Galat> {
    let l = db::langganan_sesi(&app.pool, saya.sesi)
        .await?
        .ok_or(Galat::Bentrok(
            "Pemberitahuan di perangkat ini belum dinyalakan.",
        ))?;
    match kos_worker::coba_push(&app.pool, &app.pengirim, &l)
        .await
        .map_err(Galat::Kabar)?
    {
        Hasil::Terkirim => Ok(StatusCode::NO_CONTENT),
        Hasil::Berakhir => Err(Galat::Bentrok(
            "Izin di perangkat ini sudah berakhir. Matikan, lalu nyalakan lagi.",
        )),
        Hasil::Tertunda | Hasil::Ditolak => Err(Galat::Bentrok(
            "Layanan pemberitahuan sedang terganggu. Coba lagi nanti.",
        )),
    }
}
