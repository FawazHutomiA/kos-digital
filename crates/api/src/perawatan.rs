//! Keluhan, servis barang, dan pengeluaran.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
    http::StatusCode,
    response::Response,
};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{
    berkas::Pemilik,
    notifikasi::{Jenis as JenisKabar, Kabar, Penerima},
    perawatan::{
        Diservis, IsiKeluhan, IsiPengeluaran, Keluhan as KeluhanDb, Pengeluaran as PengeluaranDb,
    },
    ruang::Ruang,
};
use kos_domain::{
    akun::Peran,
    kos::{JenisBarang, Zona},
    perawatan::{
        Langkah as LangkahDomain, Pelaku, StatusKeluhan as StatusDomain, langkah, saran_ganti,
        setahun,
    },
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::Dibuat,
    berkas::{kirim_isi, properti_saya},
    galat::IsiGalat,
    kontrak::{dalam_rentang, keterangan_sah, sebutan},
    kos::{Jenis, harga_sah, kunci_barang},
    masuk::{Anggota, Isi, Jalur},
    notifikasi::kabar,
    organisasi::{OWNER, PENGELOLA},
};

const BATAS_FOTO: usize = 3;

/// Keluhan yang belum selesai per penghuni, supaya daftar kerja tidak bisa dibanjiri.
const BATAS_TERBUKA: i64 = 10;

const SUDAH_TERCATAT: Galat =
    Galat::Bentrok("Ini sudah tercatat. Muat ulang halaman untuk melihatnya.");

fn jenis(teks: Option<&str>) -> Option<Jenis> {
    teks.and_then(JenisBarang::dari_teks).map(Into::into)
}

// ── Keluhan ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusKeluhan {
    Baru,
    Dikerjakan,
    /// Pengelola menganggap beres, pelapor belum memastikan.
    MenungguKonfirmasi,
    Selesai,
}

impl From<StatusDomain> for StatusKeluhan {
    fn from(s: StatusDomain) -> Self {
        match s {
            StatusDomain::Baru => Self::Baru,
            StatusDomain::Dikerjakan => Self::Dikerjakan,
            StatusDomain::MenungguKonfirmasi => Self::MenungguKonfirmasi,
            StatusDomain::Selesai => Self::Selesai,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Langkah {
    Kerjakan,
    /// Pekerjaannya beres menurut pengelola.
    Selesaikan,
    /// Dipastikan beres.
    Tutup,
    BukaLagi,
}

impl Langkah {
    const SEMUA: [Self; 4] = [
        Self::Kerjakan,
        Self::Selesaikan,
        Self::Tutup,
        Self::BukaLagi,
    ];
}

impl From<Langkah> for LangkahDomain {
    fn from(l: Langkah) -> Self {
        match l {
            Langkah::Kerjakan => Self::Kerjakan,
            Langkah::Selesaikan => Self::Selesaikan,
            Langkah::Tutup => Self::Tutup,
            Langkah::BukaLagi => Self::BukaLagi,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Keluhan {
    pub id: Uuid,
    pub properti: Uuid,
    pub nama_properti: String,
    /// Kosong untuk area bersama.
    #[schema(required = true)]
    pub kamar: Option<Uuid>,
    #[schema(required = true)]
    pub nomor: Option<String>,
    #[schema(required = true)]
    pub barang: Option<Uuid>,
    #[schema(required = true)]
    pub jenis: Option<Jenis>,
    pub pelapor: String,
    pub laporan_saya: bool,
    pub isi: String,
    pub status: StatusKeluhan,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
    #[schema(value_type = String, format = DateTime)]
    pub berubah_pada: Timestamp,
    /// ID berkas fotonya.
    pub foto: Vec<Uuid>,
    /// Yang boleh Anda lakukan sekarang.
    pub langkah: Vec<Langkah>,
}

fn berikutnya(saya: &Anggota, k: &KeluhanDb, l: Langkah) -> Option<StatusDomain> {
    let pelaku = Pelaku {
        pengelola: saya.peran != Peran::Penghuni,
        pelapor: k.pelapor_id == saya.pengguna.id,
    };
    let hari = Timestamp::now().duration_since(k.berubah_pada).as_hours() / 24;
    let hari = i32::try_from(hari).unwrap_or(i32::MAX);
    langkah(k.status.0, pelaku, l.into(), hari)
}

fn keluhan_keluar(saya: &Anggota, k: KeluhanDb) -> Keluhan {
    Keluhan {
        langkah: Langkah::SEMUA
            .into_iter()
            .filter(|l| berikutnya(saya, &k, *l).is_some())
            .collect(),
        id: k.id,
        properti: k.properti_id,
        nama_properti: k.nama_properti,
        kamar: k.kamar_id,
        nomor: k.nomor,
        barang: k.barang_id,
        jenis: jenis(k.jenis.as_deref()),
        laporan_saya: k.pelapor_id == saya.pengguna.id,
        pelapor: k.pelapor,
        isi: k.isi,
        status: k.status.0.into(),
        dibuat_pada: k.dibuat_pada,
        berubah_pada: k.berubah_pada,
        foto: k.foto,
    }
}

#[derive(Serialize, ToSchema)]
pub struct DaftarKeluhan {
    /// Yang belum selesai dari yang terlama, lalu 50 yang terakhir selesai.
    pub keluhan: Vec<Keluhan>,
    /// Foto dan nota bisa diunggah.
    pub bisa_unggah: bool,
}

/// Penghuni hanya melihat laporannya sendiri, penjaga hanya properti tugasnya.
#[utoipa::path(get, path = "/organisasi/{organisasi}/keluhan", operation_id = "daftarKeluhan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = DaftarKeluhan),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<DaftarKeluhan>, Galat> {
    let daftar = saya
        .ruang(&app)
        .await?
        .daftar_keluhan(saya.lingkup())
        .await?;
    Ok(Json(DaftarKeluhan {
        keluhan: daftar
            .into_iter()
            .map(|k| keluhan_keluar(&saya, k))
            .collect(),
        bisa_unggah: app.gudang.aktif(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianKeluhan {
    /// Dibuat sekali per formulir. Kiriman ulang dengan kunci yang sama tidak dicatat lagi.
    kunci: Uuid,
    properti: Uuid,
    /// Kosong berarti area bersama.
    #[schema(required = true)]
    kamar: Option<Uuid>,
    /// Barang yang bermasalah, bila ada.
    #[schema(required = true)]
    barang: Option<Uuid>,
    isi: String,
    /// Paling banyak 3 foto yang sudah diunggah.
    foto: Vec<Uuid>,
}

/// Teks bebas beberapa baris. Kosong bila isinya hanya spasi.
pub fn cerita(kolom: &'static str, teks: &str, batas: usize) -> Result<Option<String>, Galat> {
    let teks = teks.replace("\r\n", "\n").trim().to_owned();
    if teks.chars().count() > batas || teks.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Galat::IsianRinci(
            kolom,
            format!("Paling banyak {batas} huruf."),
        ));
    }
    Ok((!teks.is_empty()).then_some(teks))
}

/// Cukup untuk dikenali di layar pemberitahuan.
fn potong(teks: &str) -> String {
    let mut rapi: String = teks.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((akhir, _)) = rapi.char_indices().nth(140) {
        rapi.truncate(akhir);
        rapi.push('…');
    }
    rapi
}

/// Laporkan masalah di kamar atau area bersama.
#[utoipa::path(post, path = "/organisasi/{organisasi}/keluhan", operation_id = "buatKeluhan",
    params(("organisasi" = Uuid, Path)), request_body = IsianKeluhan, responses(
    (status = 201, body = Dibuat, description = "Juga untuk kunci yang sudah pernah dipakai"),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianKeluhan>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let mut ruang = saya.ruang(&app).await?;
    let milik = properti_saya(&mut ruang, &saya, isian.properti).await?;
    // Kiriman yang bersamaan menjadi bergiliran.
    let b = ruang
        .kunci_bangunan(isian.properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if let Some(k) = ruang.keluhan_berkunci(isian.kunci).await? {
        return if k.pelapor_id == saya.pengguna.id && k.properti_id == isian.properti {
            Ok((StatusCode::CREATED, Json(Dibuat { id: k.id })))
        } else {
            Err(SUDAH_TERCATAT)
        };
    }
    let mut tempat = format!("area bersama di {}", b.nama);
    if let Some(kamar) = isian.kamar {
        let k = ruang
            .satu_kamar(kamar, None)
            .await?
            .filter(|k| k.properti_id == isian.properti && !k.diarsipkan)
            .filter(|_| saya.peran != Peran::Penghuni || milik.contains(&kamar))
            .ok_or(Galat::TidakDitemukan)?;
        tempat = sebutan(&k.nomor, &b);
        if let Some(barang) = isian.barang {
            let ada = ruang.barang(kamar).await?;
            if !ada.iter().any(|b| b.id == barang && b.dilepas.is_none()) {
                return Err(Galat::TidakDitemukan);
            }
        }
    } else if isian.barang.is_some() {
        return Err(Galat::Isian("barang", "Pilih kamarnya dulu."));
    }
    let isi = cerita("isi", &isian.isi, 1000)?.ok_or(Galat::Isian("isi", "Tulis masalahnya."))?;
    let mut foto = isian.foto;
    foto.sort_unstable();
    foto.dedup();
    if foto.len() > BATAS_FOTO {
        return Err(Galat::Isian("foto", "Paling banyak 3 foto."));
    }
    if !foto.is_empty() {
        let bebas = ruang
            .berkas_bebas(Pemilik::Properti(isian.properti))
            .await?;
        if !foto.iter().all(|f| bebas.contains(f)) {
            return Err(Galat::Isian("foto", "Unggah lagi fotonya."));
        }
    }
    if saya.peran == Peran::Penghuni && ruang.keluhan_terbuka_saya().await? >= BATAS_TERBUKA {
        return Err(Galat::Bentrok(
            "Masih ada 10 laporan Anda yang belum selesai. Hubungi penjaga kos.",
        ));
    }
    let cuplikan = isi.clone();
    let id = ruang
        .buat_keluhan(&IsiKeluhan {
            properti: isian.properti,
            kamar: isian.kamar,
            barang: isian.barang,
            kunci: isian.kunci,
            isi,
            foto,
        })
        .await?;
    let kabar = kabar(
        JenisKabar::Keluhan,
        format!("Laporan baru: {tempat}"),
        &potong(&cuplikan),
        format!("/keluhan/{id}"),
    );
    ruang
        .kabari(Penerima::Pengelola(isian.properti), &kabar)
        .await?;
    ruang.catat("keluhan_dibuat", &tempat).await?;
    ruang.simpan().await?;
    app.kabarkan(saya.organisasi).await;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

#[derive(Serialize, ToSchema)]
pub struct CatatanKeluhan {
    pub pelaku: String,
    pub status: StatusKeluhan,
    #[schema(required = true)]
    pub catatan: Option<String>,
    #[schema(value_type = String, format = DateTime)]
    pub waktu: Timestamp,
}

#[derive(Serialize, ToSchema)]
pub struct RincianKeluhan {
    pub keluhan: Keluhan,
    /// Dari yang paling awal.
    pub riwayat: Vec<CatatanKeluhan>,
    /// Servis yang dicatat untuk keluhan ini. Kosong untuk penghuni.
    pub servis: Vec<Pengeluaran>,
    pub bisa_unggah: bool,
    /// Tanggal hari ini di lokasi kos.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
}

async fn hari_ini(ruang: &mut Ruang, properti: Uuid) -> Result<Date, Galat> {
    let b = ruang
        .bangunan(properti, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok(b.zona_waktu.0.tanggal(Timestamp::now()))
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/keluhan/{keluhan}", operation_id = "bukaKeluhan",
    params(("organisasi" = Uuid, Path), ("keluhan" = Uuid, Path)), responses(
    (status = 200, body = RincianKeluhan),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<RincianKeluhan>, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let k = ruang
        .satu_keluhan(id, saya.lingkup())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let riwayat = ruang.log_keluhan(id).await?;
    let servis = if saya.peran == Peran::Penghuni {
        Vec::new()
    } else {
        ruang.servis_keluhan(id).await?
    };
    Ok(Json(RincianKeluhan {
        hari_ini: hari_ini(&mut ruang, k.properti_id).await?,
        keluhan: keluhan_keluar(&saya, k),
        riwayat: riwayat
            .into_iter()
            .map(|l| CatatanKeluhan {
                pelaku: l.pelaku,
                status: l.status.0.into(),
                catatan: l.catatan,
                waktu: l.waktu,
            })
            .collect(),
        servis: servis.into_iter().map(Into::into).collect(),
        bisa_unggah: app.gudang.aktif(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianLangkah {
    langkah: Langkah,
    /// Wajib saat membuka lagi.
    #[schema(required = true)]
    catatan: Option<String>,
}

/// Pindahkan keluhan ke status berikutnya.
#[utoipa::path(post, path = "/organisasi/{organisasi}/keluhan/{keluhan}/langkah", operation_id = "langkahKeluhan",
    params(("organisasi" = Uuid, Path), ("keluhan" = Uuid, Path)), request_body = IsianLangkah, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn maju(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianLangkah>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    // Mengerjakan keluhan tidak pernah menjadi hak penghuni, apa pun statusnya.
    if matches!(isian.langkah, Langkah::Kerjakan | Langkah::Selesaikan) {
        saya.wajib(PENGELOLA)?;
    }
    let mut ruang = saya.ruang(&app).await?;
    ruang.kunci_keluhan(id).await?;
    let k = ruang
        .satu_keluhan(id, saya.lingkup())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let status = berikutnya(&saya, &k, isian.langkah).ok_or(Galat::Bentrok(
        "Status keluhan ini sudah berubah, atau belum bisa diubah. Muat ulang halaman.",
    ))?;
    let catatan = isian
        .catatan
        .map(|c| cerita("catatan", &c, 500))
        .transpose()?
        .flatten();
    if isian.langkah == Langkah::BukaLagi && catatan.is_none() {
        return Err(Galat::Isian("catatan", "Tulis apa yang belum beres."));
    }
    ruang.ubah_keluhan(id, status, catatan.as_deref()).await?;
    let aksi = match status {
        StatusDomain::Baru => "keluhan_dibuka_lagi",
        StatusDomain::Dikerjakan => "keluhan_dikerjakan",
        StatusDomain::MenungguKonfirmasi => "keluhan_dibereskan",
        StatusDomain::Selesai => "keluhan_selesai",
    };
    let tempat = k
        .nomor
        .map_or("area bersama".into(), |n| format!("kamar {n}"));
    // Pengelola mengabari pelapor, dan pelapor hanya mengabari bila belum beres.
    let pelapor = k.pelapor_id == saya.pengguna.id;
    let berita = match status {
        StatusDomain::Dikerjakan => Some("Laporan Anda sedang dikerjakan"),
        StatusDomain::MenungguKonfirmasi => Some("Sudah beres? Mohon dipastikan"),
        StatusDomain::Selesai if !pelapor => Some("Laporan Anda sudah ditutup"),
        StatusDomain::Selesai => None,
        StatusDomain::Baru => Some("Laporan dibuka lagi"),
    };
    if let Some(berita) = berita {
        let kabar = Kabar {
            // Pelapor yang juga pengelola cukup menerima satu.
            kunci: Some(Uuid::now_v7().to_string()),
            ..kabar(
                JenisKabar::Keluhan,
                format!("{berita}: {tempat}"),
                &potong(catatan.as_deref().unwrap_or(&k.isi)),
                format!("/keluhan/{id}"),
            )
        };
        if status == StatusDomain::Baru {
            ruang
                .kabari(Penerima::Pengelola(k.properti_id), &kabar)
                .await?;
        }
        if !pelapor {
            let untuk = Penerima::Orang(k.pelapor_id);
            ruang.kabari(untuk, &kabar).await?;
        }
    }
    ruang
        .catat(aksi, &format!("{tempat} di {}", k.nama_properti))
        .await?;
    ruang.simpan().await?;
    app.kabarkan(saya.organisasi).await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/keluhan/{keluhan}/foto/{foto}", operation_id = "bukaFotoKeluhan",
    params(("organisasi" = Uuid, Path), ("keluhan" = Uuid, Path), ("foto" = Uuid, Path)), responses(
    (status = 200, content_type = "application/octet-stream", description = "Foto atau PDF"),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_foto(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid, Uuid)>,
) -> Result<Response, Galat> {
    let (_, id, foto) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .satu_keluhan(id, saya.lingkup())
        .await?
        .filter(|k| k.foto.contains(&foto))
        .ok_or(Galat::TidakDitemukan)?;
    kirim_isi(&app, saya.organisasi, ruang, foto, "foto").await
}

// ── Pengeluaran ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kategori {
    /// Dicatat dari barangnya, bukan dari halaman pengeluaran.
    Servis,
    Listrik,
    Air,
    Internet,
    Kebersihan,
    Gaji,
    Pajak,
    /// Membeli barang.
    Barang,
    Lain,
}

impl Kategori {
    pub const SEMUA: [Self; 9] = [
        Self::Servis,
        Self::Listrik,
        Self::Air,
        Self::Internet,
        Self::Kebersihan,
        Self::Gaji,
        Self::Pajak,
        Self::Barang,
        Self::Lain,
    ];

    fn teks(self) -> &'static str {
        match self {
            Self::Servis => "servis",
            Self::Listrik => "listrik",
            Self::Air => "air",
            Self::Internet => "internet",
            Self::Kebersihan => "kebersihan",
            Self::Gaji => "gaji",
            Self::Pajak => "pajak",
            Self::Barang => "barang",
            Self::Lain => "lain",
        }
    }

    pub fn dari_teks(teks: &str) -> Self {
        Self::SEMUA
            .into_iter()
            .find(|k| k.teks() == teks)
            .unwrap_or(Self::Lain)
    }

    pub fn nama(self) -> &'static str {
        match self {
            Self::Servis => "Servis",
            Self::Listrik => "Listrik",
            Self::Air => "Air",
            Self::Internet => "Internet",
            Self::Kebersihan => "Kebersihan",
            Self::Gaji => "Gaji",
            Self::Pajak => "Pajak dan izin",
            Self::Barang => "Beli barang",
            Self::Lain => "Lain-lain",
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Pengeluaran {
    pub id: Uuid,
    pub properti: Uuid,
    pub nama_properti: String,
    pub kategori: Kategori,
    /// Hanya untuk servis.
    #[schema(required = true)]
    pub kamar: Option<Uuid>,
    #[schema(required = true)]
    pub nomor: Option<String>,
    #[schema(required = true)]
    pub jenis: Option<Jenis>,
    #[schema(required = true)]
    pub keluhan: Option<Uuid>,
    #[schema(value_type = String, format = Date)]
    pub tanggal: Date,
    /// Rupiah.
    pub jumlah: i64,
    pub catatan: String,
    pub ada_nota: bool,
    pub dicatat_oleh: String,
    #[schema(value_type = String, format = DateTime)]
    pub dicatat_pada: Timestamp,
    /// Terisi bila dibatalkan. Yang dibatalkan tidak ikut dihitung.
    #[schema(required = true)]
    pub alasan_batal: Option<String>,
}

impl From<PengeluaranDb> for Pengeluaran {
    fn from(p: PengeluaranDb) -> Self {
        Self {
            id: p.id,
            properti: p.properti_id,
            nama_properti: p.nama_properti,
            kategori: Kategori::dari_teks(&p.kategori),
            kamar: p.kamar_id,
            nomor: p.nomor,
            jenis: jenis(p.jenis.as_deref()),
            keluhan: p.keluhan_id,
            tanggal: p.tanggal,
            jumlah: p.jumlah,
            catatan: p.catatan,
            ada_nota: p.berkas_id.is_some(),
            dicatat_oleh: p.pencatat,
            dicatat_pada: p.dicatat_pada,
            alasan_batal: p.alasan_batal,
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Bulan {
    /// Tahun dan bulan, misalnya 2026-12. Kosong berarti bulan ini.
    bulan: Option<String>,
}

impl Bulan {
    pub fn baru(bulan: Option<String>) -> Self {
        Self { bulan }
    }

    /// Hari pertamanya. Kosong bila penulisannya salah.
    pub fn awal(self, hari_ini: Date) -> Option<Date> {
        match self.bulan {
            Some(teks) => format!("{teks}-01").parse().ok(),
            None => Some(hari_ini.first_of_month()),
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct BukuPengeluaran {
    /// Tahun dan bulan yang ditampilkan.
    pub bulan: String,
    /// Tanpa yang dibatalkan.
    pub jumlah: i64,
    pub pengeluaran: Vec<Pengeluaran>,
    pub bisa_unggah: bool,
    /// Tanggal hari ini di Jakarta.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
}

/// Semua pengeluaran dalam satu bulan, termasuk servis.
#[utoipa::path(get, path = "/organisasi/{organisasi}/pengeluaran", operation_id = "daftarPengeluaran",
    params(("organisasi" = Uuid, Path), Bulan), responses(
    (status = 200, body = BukuPengeluaran),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn daftar_pengeluaran(
    State(app): State<Aplikasi>,
    saya: Anggota,
    bulan: Result<Query<Bulan>, QueryRejection>,
) -> Result<Json<BukuPengeluaran>, Galat> {
    saya.wajib(OWNER)?;
    const SALAH: Galat = Galat::Isian("bulan", "Pilih bulannya lagi.");
    let hari_ini = Zona::Wib.tanggal(Timestamp::now());
    let dari = bulan.map_err(|_| SALAH)?.0.awal(hari_ini).ok_or(SALAH)?;
    let ke = dari.checked_add(1.month()).map_err(|_| SALAH)?;
    let daftar = saya.ruang(&app).await?.daftar_pengeluaran(dari, ke).await?;
    Ok(Json(BukuPengeluaran {
        bulan: dari.strftime("%Y-%m").to_string(),
        jumlah: daftar
            .iter()
            .filter(|p| p.alasan_batal.is_none())
            .map(|p| p.jumlah)
            .sum(),
        pengeluaran: daftar.into_iter().map(Into::into).collect(),
        bisa_unggah: app.gudang.aktif(),
        hari_ini,
    }))
}

/// Jawaban untuk kunci yang sudah pernah dipakai, bila ada.
async fn sudah_tercatat(
    ruang: &mut Ruang,
    saya: &Anggota,
    kunci: Uuid,
    barang: Option<Uuid>,
    jumlah: i64,
    tanggal: Date,
) -> Result<Option<(StatusCode, Json<Dibuat>)>, Galat> {
    match ruang.pengeluaran_berkunci(kunci).await? {
        None => Ok(None),
        Some(p)
            if p.dicatat_oleh == saya.pengguna.id
                && (p.barang_id, p.jumlah, p.tanggal) == (barang, jumlah, tanggal) =>
        {
            Ok(Some((StatusCode::CREATED, Json(Dibuat { id: p.id }))))
        }
        Some(_) => Err(SUDAH_TERCATAT),
    }
}

async fn nota_sah(ruang: &mut Ruang, properti: Uuid, berkas: Option<Uuid>) -> Result<(), Galat> {
    match berkas {
        Some(id)
            if !ruang
                .berkas_bebas(Pemilik::Properti(properti))
                .await?
                .contains(&id) =>
        {
            Err(Galat::Isian("berkas", "Unggah lagi notanya."))
        }
        _ => Ok(()),
    }
}

fn tanggal_belanja(tanggal: Date, hari_ini: Date) -> Result<Date, Galat> {
    dalam_rentang(
        "tanggal",
        tanggal,
        hari_ini.saturating_sub(2.years()),
        hari_ini,
    )
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPengeluaran {
    /// Dibuat sekali per formulir. Kiriman ulang dengan kunci yang sama tidak dicatat lagi.
    kunci: Uuid,
    properti: Uuid,
    /// Selain servis, yang dicatat dari barangnya.
    kategori: Kategori,
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    /// Rupiah.
    jumlah: i64,
    catatan: String,
    /// Nota yang sudah diunggah.
    #[schema(required = true)]
    berkas: Option<Uuid>,
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/pengeluaran", operation_id = "catatPengeluaran",
    params(("organisasi" = Uuid, Path)), request_body = IsianPengeluaran, responses(
    (status = 201, body = Dibuat, description = "Juga untuk kunci yang sudah pernah dipakai dengan isi yang sama"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn catat_pengeluaran(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianPengeluaran>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(isian.properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let (kunci, jumlah, tanggal) = (isian.kunci, isian.jumlah, isian.tanggal);
    if let Some(ada) = sudah_tercatat(&mut ruang, &saya, kunci, None, jumlah, tanggal).await? {
        return Ok(ada);
    }
    if isian.kategori == Kategori::Servis {
        return Err(Galat::Isian(
            "kategori",
            "Servis dicatat dari barangnya, supaya masuk ke riwayat barang itu.",
        ));
    }
    if harga_sah("jumlah", jumlah)? == 0 {
        return Err(Galat::Isian("jumlah", "Isi jumlahnya."));
    }
    let tanggal = tanggal_belanja(tanggal, b.zona_waktu.0.tanggal(Timestamp::now()))?;
    let catatan = keterangan_sah("catatan", &isian.catatan, 200)?;
    nota_sah(&mut ruang, isian.properti, isian.berkas).await?;
    let id = ruang
        .catat_pengeluaran(&IsiPengeluaran {
            properti: isian.properti,
            kategori: isian.kategori.teks(),
            servis: None,
            kunci,
            tanggal,
            jumlah,
            catatan: catatan.clone(),
            berkas: isian.berkas,
        })
        .await?;
    ruang
        .catat("pengeluaran_dicatat", &format!("{catatan} di {}", b.nama))
        .await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBatalPengeluaran {
    alasan: String,
}

/// Batalkan pengeluaran atau servis yang salah catat. Barisnya tetap terlihat.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pengeluaran/{pengeluaran}/batalkan", operation_id = "batalkanPengeluaran",
    params(("organisasi" = Uuid, Path), ("pengeluaran" = Uuid, Path)), request_body = IsianBatalPengeluaran, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn batalkan_pengeluaran(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBatalPengeluaran>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let p = ruang
        .satu_pengeluaran(id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let alasan = keterangan_sah("alasan", &isian.alasan, 200)?;
    if !ruang.batalkan_pengeluaran(id, &alasan).await? {
        return Err(Galat::Bentrok(
            "Pengeluaran ini sudah dibatalkan. Muat ulang halaman.",
        ));
    }
    ruang
        .catat(
            "pengeluaran_dibatalkan",
            &format!("{} di {}", p.catatan, p.nama_properti),
        )
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Penjaga hanya bisa membuka nota servis di properti tugasnya.
#[utoipa::path(get, path = "/organisasi/{organisasi}/pengeluaran/{pengeluaran}/nota", operation_id = "bukaNota",
    params(("organisasi" = Uuid, Path), ("pengeluaran" = Uuid, Path)), responses(
    (status = 200, content_type = "application/octet-stream", description = "Foto atau PDF"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_nota(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Response, Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let nota = ruang
        .satu_pengeluaran(id, saya.batas_properti())
        .await?
        .filter(|p| saya.peran == Peran::Owner || p.barang_id.is_some())
        .and_then(|p| p.berkas_id)
        .ok_or(Galat::TidakDitemukan)?;
    kirim_isi(&app, saya.organisasi, ruang, nota, "nota").await
}

// ── Servis dan saran ganti ──────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianServis {
    /// Dibuat sekali per formulir. Kiriman ulang dengan kunci yang sama tidak dicatat lagi.
    kunci: Uuid,
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    /// Rupiah. Nol bila gratis, misalnya masih garansi.
    jumlah: i64,
    /// Apa yang dikerjakan.
    catatan: String,
    /// Foto nota yang sudah diunggah. Wajib bagi penjaga bila ada biayanya.
    #[schema(required = true)]
    berkas: Option<Uuid>,
    /// Keluhan yang dibereskan servis ini.
    #[schema(required = true)]
    keluhan: Option<Uuid>,
}

/// Catat servis. Biayanya langsung menjadi pengeluaran, jadi tidak perlu dicatat lagi.
#[utoipa::path(post, path = "/organisasi/{organisasi}/barang/{barang}/servis", operation_id = "catatServis",
    params(("organisasi" = Uuid, Path), ("barang" = Uuid, Path)), request_body = IsianServis, responses(
    (status = 201, body = Dibuat, description = "Juga untuk kunci yang sudah pernah dipakai dengan isi yang sama"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn catat_servis(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianServis>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let (barang, k, hari_ini, sebutan) =
        kunci_barang(&mut ruang, id, saya.batas_properti()).await?;
    let (kunci, jumlah, tanggal) = (isian.kunci, isian.jumlah, isian.tanggal);
    if let Some(ada) = sudah_tercatat(&mut ruang, &saya, kunci, Some(id), jumlah, tanggal).await? {
        return Ok(ada);
    }
    if let Some(keluhan) = isian.keluhan {
        ruang
            .satu_keluhan(keluhan, saya.lingkup())
            .await?
            .filter(|q| q.kamar_id == Some(k.id))
            .ok_or(Galat::TidakDitemukan)?;
    }
    let jumlah = harga_sah("jumlah", jumlah)?;
    let tanggal = tanggal_belanja(tanggal, hari_ini)?;
    if barang.dipasang.is_some_and(|d| tanggal < d) {
        return Err(Galat::Isian(
            "tanggal",
            "Tanggal servis tidak boleh sebelum barangnya dipasang.",
        ));
    }
    let catatan = keterangan_sah("catatan", &isian.catatan, 200)?;
    let wajib_nota = saya.peran == Peran::Penjaga && jumlah > 0 && app.gudang.aktif();
    if wajib_nota && isian.berkas.is_none() {
        return Err(Galat::Isian("berkas", "Lampirkan foto notanya."));
    }
    nota_sah(&mut ruang, k.properti_id, isian.berkas).await?;
    let servis = ruang
        .catat_pengeluaran(&IsiPengeluaran {
            properti: k.properti_id,
            kategori: Kategori::Servis.teks(),
            servis: Some(Diservis {
                kamar: k.id,
                barang: id,
                keluhan: isian.keluhan,
            }),
            kunci,
            tanggal,
            jumlah,
            catatan,
            berkas: isian.berkas,
        })
        .await?;
    ruang.catat("servis_dicatat", &sebutan).await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id: servis })))
}

/// Riwayat servis satu barang.
#[derive(Serialize, ToSchema)]
pub struct Perawatan {
    /// Dari yang terbaru, tanpa yang dibatalkan.
    pub servis: Vec<Pengeluaran>,
    /// Selama 365 hari terakhir.
    pub kali_setahun: usize,
    pub biaya_setahun: i64,
    /// Lebih murah diganti daripada diservis lagi. Hanya dihitung bila harga
    /// barunya sudah diisi owner.
    pub saran_ganti: bool,
}

/// Riwayat servis semua barang ini, menurut ID barangnya.
pub async fn perawatan(
    ruang: &mut Ruang,
    properti: Uuid,
    barang: &[(Uuid, JenisBarang)],
    hari_ini: Date,
) -> Result<HashMap<Uuid, Perawatan>, Galat> {
    let harga = ruang.harga_barang(Some(properti)).await?;
    let id: Vec<Uuid> = barang.iter().map(|(id, _)| *id).collect();
    let mut servis: HashMap<Uuid, Vec<PengeluaranDb>> = HashMap::new();
    for s in ruang.servis(&id).await? {
        if let Some(barang) = s.barang_id {
            servis.entry(barang).or_default().push(s);
        }
    }
    Ok(barang
        .iter()
        .map(|(id, jenis)| {
            let servis = servis.remove(id).unwrap_or_default();
            let s = setahun(servis.iter().map(|s| (s.tanggal, s.jumlah)), hari_ini);
            let baru = harga.iter().find(|(_, j, _)| j == jenis);
            let isi = Perawatan {
                kali_setahun: s.kali,
                biaya_setahun: s.biaya,
                saran_ganti: baru.is_some_and(|(_, _, harga)| saran_ganti(s, *harga)),
                servis: servis.into_iter().map(Into::into).collect(),
            };
            (*id, isi)
        })
        .collect())
}

#[derive(Serialize, ToSchema)]
pub struct SaranGanti {
    pub barang: Uuid,
    pub jenis: Jenis,
    pub properti: Uuid,
    pub nama_properti: String,
    pub kamar: Uuid,
    pub nomor: String,
    pub kali_setahun: usize,
    pub biaya_setahun: i64,
    pub harga_baru: i64,
}

/// Barang yang lebih murah diganti daripada diservis lagi.
#[utoipa::path(get, path = "/organisasi/{organisasi}/saran-ganti", operation_id = "daftarSaranGanti",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [SaranGanti]),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_saran(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<SaranGanti>>, Galat> {
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let barang = ruang.barang_diservis(saya.batas_properti()).await?;
    let harga = ruang.harga_barang(None).await?;
    let id: Vec<Uuid> = barang.iter().map(|b| b.id).collect();
    let servis = ruang.servis(&id).await?;
    let hari_ini = Zona::Wib.tanggal(Timestamp::now());
    let saran = barang.into_iter().filter_map(|b| {
        let (_, _, harga_baru) = harga
            .iter()
            .find(|(p, j, _)| *p == b.properti_id && *j == b.jenis.0)?;
        let milik = servis.iter().filter(|s| s.barang_id == Some(b.id));
        let s = setahun(milik.map(|s| (s.tanggal, s.jumlah)), hari_ini);
        saran_ganti(s, *harga_baru).then_some(SaranGanti {
            barang: b.id,
            jenis: b.jenis.0.into(),
            properti: b.properti_id,
            nama_properti: b.nama_properti,
            kamar: b.kamar_id,
            nomor: b.nomor,
            kali_setahun: s.kali,
            biaya_setahun: s.biaya,
            harga_baru: *harga_baru,
        })
    });
    Ok(Json(saran.collect()))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct HargaBarang {
    pub jenis: Jenis,
    /// Rupiah untuk satu barang baru.
    pub harga: i64,
}

/// Ganti seluruh daftar harga barang baru. Jenis yang tidak disebut menjadi kosong.
#[utoipa::path(put, path = "/organisasi/{organisasi}/properti/{properti}/harga-barang", operation_id = "aturHargaBarang",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = Vec<HargaBarang>, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_harga(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<Vec<HargaBarang>>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let mut harga: Vec<(JenisBarang, i64)> = Vec::new();
    for h in isian {
        let jenis = JenisBarang::from(h.jenis);
        let kolom = jenis.teks();
        if harga_sah(kolom, h.harga)? == 0 || harga.iter().any(|(j, _)| *j == jenis) {
            return Err(Galat::Isian(kolom, "Isi harganya, atau kosongkan."));
        }
        harga.push((jenis, h.harga));
    }
    ruang.atur_harga_barang(id, &harga).await?;
    ruang.catat("harga_barang_diatur", &b.nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}
