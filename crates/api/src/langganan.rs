//! Paket, tagihan langganan, izin bantuan, dan ekspor data. Semuanya untuk owner.

use std::io::Write;

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{
        StatusCode,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
    },
    response::Response,
};
use jiff::{Timestamp, civil::Date};
use kos_db::{
    ekspor::TABEL,
    langganan::{self, HasilFaktur, PaketDb, StatusFaktur},
};
use kos_domain::{
    akun::baca_nama,
    kos::Zona,
    langganan::{Keadaan, Langganan, PILIHAN_BULAN, Paket},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    Aplikasi, Galat,
    galat::IsiGalat,
    masuk::{Anggota, Isi, Jalur},
    organisasi::OWNER,
    tabel::{Tulis, tulis},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = Paket)]
pub enum PaketApi {
    Gratis,
    Dasar,
    Pro,
}

impl From<Paket> for PaketApi {
    fn from(p: Paket) -> Self {
        match p {
            Paket::Gratis => Self::Gratis,
            Paket::Dasar => Self::Dasar,
            Paket::Pro => Self::Pro,
        }
    }
}

impl From<PaketApi> for Paket {
    fn from(p: PaketApi) -> Self {
        match p {
            PaketApi::Gratis => Self::Gratis,
            PaketApi::Dasar => Self::Dasar,
            PaketApi::Pro => Self::Pro,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeadaanLangganan {
    Coba,
    Aktif,
    /// Masa berlakunya habis, tetapi kosnya masih berjalan beberapa hari.
    Tenggang,
    /// Data hanya bisa dibaca dan diunduh.
    Berakhir,
}

pub fn hari_ini() -> Date {
    Zona::Wib.tanggal(Timestamp::now())
}

pub fn keadaan(l: &Langganan) -> KeadaanLangganan {
    match l.keadaan(hari_ini()) {
        Keadaan::Aktif if l.coba => KeadaanLangganan::Coba,
        Keadaan::Aktif => KeadaanLangganan::Aktif,
        Keadaan::Tenggang => KeadaanLangganan::Tenggang,
        Keadaan::Berakhir => KeadaanLangganan::Berakhir,
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusTagihanLangganan {
    Menunggu,
    Diperiksa,
    Lunas,
    Batal,
}

#[derive(Serialize, ToSchema)]
pub struct TagihanLangganan {
    pub id: Uuid,
    /// Ditulis di berita transfer.
    pub nomor: String,
    pub paket: PaketApi,
    pub bulan: i16,
    /// Jumlah kamar saat tagihan dibuat.
    pub kamar: i32,
    pub harga: i64,
    /// Sisa paket lama yang belum terpakai.
    pub potongan: i64,
    /// Yang harus ditransfer.
    pub jumlah: i64,
    pub status: StatusTagihanLangganan,
    #[schema(required = true)]
    pub pengirim: Option<String>,
    /// Alasan bila transfernya tidak ditemukan.
    #[schema(required = true)]
    pub catatan: Option<String>,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub dari: Option<Date>,
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub sampai: Option<Date>,
}

impl From<langganan::Faktur> for TagihanLangganan {
    fn from(f: langganan::Faktur) -> Self {
        Self {
            id: f.id,
            nomor: format!("TK-{:05}", f.nomor),
            paket: f.paket.0.into(),
            bulan: f.bulan,
            kamar: f.kamar,
            harga: f.harga,
            potongan: f.potongan,
            jumlah: f.harga - f.potongan,
            status: match f.status {
                StatusFaktur::Menunggu => StatusTagihanLangganan::Menunggu,
                StatusFaktur::Diperiksa => StatusTagihanLangganan::Diperiksa,
                StatusFaktur::Lunas => StatusTagihanLangganan::Lunas,
                StatusFaktur::Batal => StatusTagihanLangganan::Batal,
            },
            pengirim: f.pengirim,
            catatan: f.catatan,
            dibuat_pada: f.dibuat_pada,
            dari: f.dari,
            sampai: f.sampai,
        }
    }
}

/// Satu paket dan harganya untuk kos ini.
#[derive(Serialize, ToSchema)]
pub struct PilihanPaket {
    pub paket: PaketApi,
    pub harga_kamar: i64,
    pub harga_minimum: i64,
    /// Harga sebulan dengan jumlah kamar sekarang.
    pub sebulan: i64,
    pub kuota_ai: i64,
    /// Kenapa paket ini belum bisa dipilih. Kosong berarti bisa.
    #[schema(required = true)]
    pub halangan: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct KeadaanPaket {
    pub paket: PaketApi,
    pub keadaan: KeadaanLangganan,
    /// Hari terakhir yang dibayar atau dicoba. Kosong untuk paket Gratis.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub sampai: Option<Date>,
    /// Hari terakhir sebelum kosnya hanya-baca.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub terkunci_setelah: Option<Date>,
    pub kamar: i64,
    pub penjaga: i64,
    pub ai_terpakai: i64,
    pub ai_kuota: i64,
    pub pilihan: Vec<PilihanPaket>,
    /// Rekening tujuan. Kosong berarti langganan berbayar belum dibuka.
    pub cara_bayar: String,
    /// Yang terbaru lebih dulu.
    pub tagihan: Vec<TagihanLangganan>,
}

fn halangan(l: &Langganan, paket: Paket, i: langganan::Isi) -> Option<String> {
    if !l.boleh_pilih(paket, hari_ini()) {
        return Some(format!(
            "Bisa dipilih setelah paket {} Anda habis.",
            l.paket.nama()
        ));
    }
    if let Some(batas) = paket.batas_kamar().filter(|b| i.kamar > *b) {
        return Some(format!(
            "Paling banyak {batas} kamar. Anda punya {}.",
            i.kamar
        ));
    }
    match paket.batas_penjaga() {
        Some(0) if i.penjaga > 0 => {
            Some(format!("Tanpa penjaga. Anda punya {} penjaga.", i.penjaga))
        }
        Some(batas) if i.penjaga > batas => Some(format!(
            "Paling banyak {batas} penjaga. Anda punya {}.",
            i.penjaga
        )),
        _ => None,
    }
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/langganan", operation_id = "bukaLangganan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = KeadaanPaket),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(State(app): State<Aplikasi>, saya: Anggota) -> Result<Json<KeadaanPaket>, Galat> {
    saya.wajib(OWNER)?;
    let l = saya.langganan;
    let mut ruang = saya.ruang(&app).await?;
    let i = ruang.isi_paket().await?;
    let ai = ruang.terpakai_ai().await?;
    let tagihan = ruang.daftar_faktur().await?;
    drop(ruang);
    Ok(Json(KeadaanPaket {
        paket: l.paket.into(),
        keadaan: keadaan(&l),
        sampai: l.sampai,
        terkunci_setelah: l.terkunci_setelah(),
        kamar: i.kamar,
        penjaga: i.penjaga,
        ai_terpakai: ai.sebulan,
        ai_kuota: l.kuota_ai(i.kamar),
        pilihan: Paket::SEMUA
            .into_iter()
            .map(|p| PilihanPaket {
                paket: p.into(),
                harga_kamar: p.harga_kamar(),
                harga_minimum: p.harga_minimum(),
                sebulan: p.harga(i.kamar, 1),
                kuota_ai: p.kuota_ai(i.kamar),
                halangan: halangan(&l, p, i),
            })
            .collect(),
        cara_bayar: langganan::cara_bayar(&app.pool).await?,
        tagihan: tagihan.into_iter().map(Into::into).collect(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianLangganan {
    paket: PaketApi,
    /// 1, 3, 6, atau 12.
    bulan: i16,
}

/// Buat tagihan langganan. Tagihan lama yang belum dibayar diganti.
#[utoipa::path(post, path = "/organisasi/{organisasi}/langganan", operation_id = "pilihPaket",
    params(("organisasi" = Uuid, Path)), request_body = IsianLangganan, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn pilih(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianLangganan>,
) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    let paket: Paket = isian.paket.into();
    let (organisasi, pelaku) = (saya.organisasi, saya.pengguna.id);
    if paket == Paket::Gratis {
        return if langganan::pilih_gratis(&app.pool, organisasi, pelaku, hari_ini()).await? {
            Ok(StatusCode::NO_CONTENT)
        } else {
            Err(Galat::Bentrok(
                "Paket Gratis hanya untuk paling banyak 5 kamar tanpa penjaga, setelah paket berbayar Anda habis.",
            ))
        };
    }
    if !PILIHAN_BULAN.contains(&isian.bulan) {
        return Err(Galat::Isian("bulan", "Pilih 1, 3, 6, atau 12 bulan."));
    }
    if langganan::cara_bayar(&app.pool).await?.is_empty() {
        return Err(Galat::Bentrok(
            "Langganan berbayar belum dibuka. Kos Anda tetap berjalan seperti biasa.",
        ));
    }
    let hasil = langganan::buat_faktur(
        &app.pool,
        organisasi,
        pelaku,
        paket,
        isian.bulan,
        hari_ini(),
    )
    .await?;
    match hasil {
        HasilFaktur::Dibuat => Ok(StatusCode::NO_CONTENT),
        HasilFaktur::MasihDiperiksa => Err(Galat::Bentrok(
            "Pembayaran sebelumnya masih diperiksa. Tunggu sampai selesai.",
        )),
        HasilFaktur::BelumBoleh => Err(Galat::Bentrok(
            "Paket yang lebih murah bisa dipilih setelah paket Anda yang sekarang habis.",
        )),
        HasilFaktur::TidakMuat => Err(Galat::BatasPaket(
            "Penjaga Anda lebih banyak dari batas paket ini.",
        )),
        HasilFaktur::TerlaluPendek => Err(Galat::Isian(
            "bulan",
            "Pilih jangka yang lebih panjang, supaya sisa paket lama Anda tidak hangus.",
        )),
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBayar {
    /// Nama pemilik rekening yang dipakai.
    pengirim: String,
}

/// Owner menyatakan sudah mentransfer. Admin Tom Kos yang memeriksanya.
#[utoipa::path(post, path = "/organisasi/{organisasi}/langganan/{faktur}/bayar", operation_id = "bayarLangganan",
    params(("organisasi" = Uuid, Path), ("faktur" = Uuid, Path)), request_body = IsianBayar, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn bayar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBayar>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let pengirim = baca_nama(&isian.pengirim).ok_or(Galat::Isian(
        "pengirim",
        "Isi nama pemilik rekening yang Anda pakai.",
    ))?;
    let (organisasi, pelaku) = (saya.organisasi, saya.pengguna.id);
    if langganan::bayar_faktur(&app.pool, organisasi, pelaku, id, &pengirim).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Galat::TidakDitemukan)
    }
}

#[utoipa::path(delete, path = "/organisasi/{organisasi}/langganan/{faktur}", operation_id = "batalkanLangganan",
    params(("organisasi" = Uuid, Path), ("faktur" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn batalkan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    if langganan::batalkan_faktur(&app.pool, saya.organisasi, saya.pengguna.id, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Galat::TidakDitemukan)
    }
}

// ── Akses bantuan ───────────────────────────────────────────────────────────

const PILIHAN_JAM: [i32; 3] = [1, 24, 72];

#[derive(Serialize, ToSchema)]
pub struct AksesBantuan {
    pub id: Uuid,
    pub admin: String,
    /// Metode dan bentuk alamatnya, misalnya `GET /kontrak/{kontrak}`.
    pub rute: String,
    #[schema(value_type = String, format = DateTime)]
    pub waktu: Timestamp,
}

#[derive(Serialize, ToSchema)]
pub struct Bantuan {
    /// Kosong bila tidak ada izin yang berlaku.
    #[schema(required = true, value_type = Option<String>, format = DateTime)]
    pub sampai: Option<Timestamp>,
    /// Seratus akses terakhir, yang terbaru lebih dulu.
    pub akses: Vec<AksesBantuan>,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/bantuan", operation_id = "bukaBantuan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = Bantuan),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_bantuan(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Bantuan>, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let sampai = ruang.izin_bantuan().await?.map(|i| i.sampai);
    let akses = ruang.daftar_akses().await?;
    Ok(Json(Bantuan {
        sampai,
        akses: akses
            .into_iter()
            .map(|a| AksesBantuan {
                id: a.id,
                admin: a.admin,
                rute: a.rute,
                waktu: a.waktu,
            })
            .collect(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBantuan {
    /// 1, 24, atau 72.
    jam: i32,
}

/// Izinkan admin Tom Kos melihat data kos ini untuk sementara.
#[utoipa::path(post, path = "/organisasi/{organisasi}/bantuan", operation_id = "izinkanBantuan",
    params(("organisasi" = Uuid, Path)), request_body = IsianBantuan, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn izinkan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianBantuan>,
) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    if !PILIHAN_JAM.contains(&isian.jam) {
        return Err(Galat::Isian("jam", "Pilih 1 jam, 1 hari, atau 3 hari."));
    }
    let mut ruang = saya.ruang(&app).await?;
    ruang.beri_izin(isian.jam).await?;
    ruang
        .catat("bantuan_diizinkan", &format!("{} jam", isian.jam))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Berlaku seketika.
#[utoipa::path(delete, path = "/organisasi/{organisasi}/bantuan", operation_id = "hentikanBantuan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn hentikan(State(app): State<Aplikasi>, saya: Anggota) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    if ruang.cabut_izin().await? {
        ruang.catat("bantuan_dihentikan", "").await?;
        ruang.simpan().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

// ── Ekspor ──────────────────────────────────────────────────────────────────

/// Semua data kos ini, satu CSV untuk setiap jenis. Selalu tersedia, juga di
/// paket Gratis dan setelah langganan berakhir.
#[utoipa::path(get, path = "/organisasi/{organisasi}/ekspor", operation_id = "eksporData",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = crate::berkas::IsiBerkas, content_type = "application/zip"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn ekspor(State(app): State<Aplikasi>, saya: Anggota) -> Result<Response, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let mut isi = Vec::with_capacity(TABEL.len());
    for t in TABEL {
        isi.push((t, ruang.ekspor(t).await?));
    }
    ruang.catat("data_diekspor", "").await?;
    ruang.simpan().await?;
    let zip = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (t, baris) in isi {
            zip.start_file(format!("{}.csv", t.nama), SimpleFileOptions::default())?;
            let baris = baris
                .into_iter()
                .map(|b| b.into_iter().map(Tulis::from).collect());
            zip.write_all(&tulis(t.judul, baris))?;
        }
        Ok(zip.finish()?.into_inner())
    })
    .await
    .map_err(|e| Galat::Berkas(e.into()))?
    .map_err(Galat::Berkas)?;
    Response::builder()
        .header(CONTENT_TYPE, "application/zip")
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(
            CONTENT_DISPOSITION,
            format!("attachment; filename=\"data-kos-{}.zip\"", hari_ini()),
        )
        .body(Body::from(zip))
        .map_err(|e| Galat::Berkas(e.into()))
}

impl From<PaketDb> for PaketApi {
    fn from(p: PaketDb) -> Self {
        p.0.into()
    }
}
