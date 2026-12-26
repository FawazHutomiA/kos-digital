//! Tagihan dan pembayaran. Owner mengesahkan, penjaga mencatat setoran tunai,
//! dan penghuni mengirim bukti transfer.

use axum::{
    Json,
    body::Body,
    extract::{State, rejection::BytesRejection},
    http::{
        StatusCode,
        header::{
            CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
        },
    },
    response::Response,
};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{
    kontrak::{Kontrak as KontrakDb, Lingkup},
    ruang::Ruang,
    tagihan::{
        IsiPembayaran, Metode as MetodeDb, Pembayaran as PembayaranDb,
        StatusPembayaran as StatusPembayaranDb, Tagihan as TagihanDb, letak_berkas,
    },
};
use kos_domain::{
    akun::Peran,
    kontrak::Status,
    tagihan::{
        Aturan, Bayar, StatusBayar as BayarDomain, StatusTagihan as TagihanDomain, hitung,
        status_bayar, status_tagihan,
    },
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::Dibuat,
    galat::IsiGalat,
    kontrak::{dalam_rentang, keterangan_sah, kunci_kontrak, lihat_nominal, sebutan},
    kos::harga_sah,
    kuitansi::{self, Kuitansi, nomor_kuitansi},
    masuk::{Anggota, Isi, Jalur},
    organisasi::{OWNER, PENGELOLA},
};

/// Vercel menolak kiriman di atas 4,5 MB.
pub const BATAS_BERKAS: usize = 4 * 1024 * 1024;

/// Yang masih menunggu di satu kontrak, supaya antrean owner tidak bisa dibanjiri.
const BATAS_MENUNGGU: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusBayar {
    Menunggak,
    /// Jatuh tempo dalam tujuh hari.
    Segera,
    /// Tidak ada yang harus dibayar dalam waktu dekat.
    Lunas,
}

impl From<BayarDomain> for StatusBayar {
    fn from(s: BayarDomain) -> Self {
        match s {
            BayarDomain::Menunggak => Self::Menunggak,
            BayarDomain::Segera => Self::Segera,
            BayarDomain::Lunas => Self::Lunas,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusTagihan {
    Menunggak,
    Segera,
    Mendatang,
    Lunas,
    Batal,
}

impl From<TagihanDomain> for StatusTagihan {
    fn from(s: TagihanDomain) -> Self {
        match s {
            TagihanDomain::Menunggak => Self::Menunggak,
            TagihanDomain::Segera => Self::Segera,
            TagihanDomain::Mendatang => Self::Mendatang,
            TagihanDomain::Lunas => Self::Lunas,
            TagihanDomain::Batal => Self::Batal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusPembayaran {
    /// Belum disahkan owner, jadi belum mengurangi tagihan.
    Menunggu,
    Sah,
    Ditolak,
    Batal,
}

impl From<StatusPembayaranDb> for StatusPembayaran {
    fn from(s: StatusPembayaranDb) -> Self {
        match s {
            StatusPembayaranDb::Menunggu => Self::Menunggu,
            StatusPembayaranDb::Sah => Self::Sah,
            StatusPembayaranDb::Ditolak => Self::Ditolak,
            StatusPembayaranDb::Batal => Self::Batal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Metode {
    Tunai,
    Transfer,
    /// Dipotong dari uang jaminan saat keluar.
    Jaminan,
}

impl From<MetodeDb> for Metode {
    fn from(m: MetodeDb) -> Self {
        match m {
            MetodeDb::Tunai => Self::Tunai,
            MetodeDb::Transfer => Self::Transfer,
            MetodeDb::Jaminan => Self::Jaminan,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaraBayar {
    Tunai,
    Transfer,
}

// ── Hitungan bersama ────────────────────────────────────────────────────────

pub struct Posisi {
    pub tagihan: Vec<(StatusTagihan, i64, i64)>,
    pub status: StatusBayar,
    /// Sisa tagihan yang sudah lewat jatuh tempo, termasuk dendanya.
    pub tunggakan: i64,
    /// Jatuh tempo dan sisa tagihan tertua yang belum lunas.
    pub berikut: Option<(Date, i64)>,
    pub sisa: i64,
    pub saldo: i64,
}

/// Isi `tagihan` berurutan: status, denda, dan yang sudah dibayar.
pub fn posisi(tagihan: &[TagihanDb], bayar: &[Bayar], hari_ini: Date) -> Posisi {
    let isi: Vec<_> = tagihan.iter().map(TagihanDb::hitungan).collect();
    let h = hitung(&isi, bayar, hari_ini);
    let semua: Vec<_> = isi
        .iter()
        .zip(&h.posisi)
        .map(|(t, p)| (status_tagihan(t, p, hari_ini), t.jatuh_tempo, p, p.sisa(t)))
        .collect();
    Posisi {
        status: status_bayar(semua.iter().map(|s| s.0)).into(),
        tunggakan: semua
            .iter()
            .filter(|s| s.0 == TagihanDomain::Menunggak)
            .map(|s| s.3)
            .sum(),
        berikut: semua.iter().find(|s| s.3 > 0).map(|s| (s.1, s.3)),
        sisa: semua.iter().map(|s| s.3).sum(),
        saldo: h.saldo,
        tagihan: semua
            .iter()
            .map(|s| (s.0.into(), s.2.denda, s.2.terbayar))
            .collect(),
    }
}

// ── Membaca ─────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct RingkasTagihan {
    pub kontrak: Uuid,
    pub nama: String,
    pub properti: Uuid,
    pub nomor: String,
    /// Sudah keluar, tetapi hitungannya belum selesai.
    pub sudah_keluar: bool,
    pub status: StatusBayar,
    /// Jatuh tempo tagihan tertua yang belum lunas.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub jatuh_tempo: Option<Date>,
    /// Sisa tagihan tertua itu. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub sisa: Option<i64>,
    /// Semua yang sudah lewat jatuh tempo, termasuk denda.
    #[schema(required = true)]
    pub tunggakan: Option<i64>,
    /// Uang yang belum terpakai. Untuk yang sudah keluar, ini harus dikembalikan.
    #[schema(required = true)]
    pub saldo: Option<i64>,
}

/// Penghuni yang masih tinggal, dan yang sudah keluar tetapi hitungannya belum selesai.
#[utoipa::path(get, path = "/organisasi/{organisasi}/tagihan", operation_id = "daftarTagihan",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [RingkasTagihan]),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<RingkasTagihan>>, Galat> {
    let mut ruang = saya.ruang(&app).await?;
    let kontrak = ruang.daftar_kontrak(saya.lingkup()).await?;
    let buku = ruang.semua_buku(None).await?;
    let zona = ruang.semua_zona().await?;
    let kini = Timestamp::now();
    let nominal = lihat_nominal(&saya);
    Ok(Json(
        kontrak
            .into_iter()
            .filter_map(|k| {
                let hari_ini = zona.get(&k.properti_id)?.0.tanggal(kini);
                let (tagihan, bayar) = buku
                    .get(&k.id)
                    .map_or((&[][..], &[][..]), |(t, b)| (t.as_slice(), b.as_slice()));
                let p = posisi(tagihan, bayar, hari_ini);
                let sudah_keluar = k.status.0 != Status::Aktif;
                if k.status.0 == Status::Usulan || (sudah_keluar && p.sisa == 0 && p.saldo == 0) {
                    return None;
                }
                Some(RingkasTagihan {
                    kontrak: k.id,
                    nama: k.nama,
                    properti: k.properti_id,
                    nomor: k.nomor,
                    sudah_keluar,
                    status: p.status,
                    jatuh_tempo: p.berikut.map(|b| b.0),
                    sisa: p.berikut.map(|b| b.1).filter(|_| nominal),
                    tunggakan: nominal.then_some(p.tunggakan),
                    saldo: nominal.then_some(p.saldo),
                })
            })
            .collect(),
    ))
}

#[derive(Serialize, ToSchema)]
pub struct Tagihan {
    pub id: Uuid,
    /// Kekurangan dari proses keluar, bukan sewa.
    pub keluar: bool,
    /// Awal periode, sekaligus jatuh temponya.
    #[schema(value_type = String, format = Date)]
    pub dari: Date,
    /// Awal periode berikutnya. Kosong bila bukan sewa.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub sampai: Option<Date>,
    pub status: StatusTagihan,
    /// Nominal di bawah ini kosong bila Anda tidak boleh melihatnya.
    #[schema(required = true)]
    pub jumlah: Option<i64>,
    #[schema(required = true)]
    pub denda: Option<i64>,
    #[schema(required = true)]
    pub terbayar: Option<i64>,
    #[schema(required = true)]
    pub sisa: Option<i64>,
    pub denda_dihapus: bool,
    #[schema(required = true)]
    pub alasan_batal: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Pembayaran {
    pub id: Uuid,
    pub kontrak: Uuid,
    pub nama: String,
    pub properti: Uuid,
    pub nomor: String,
    /// Kosong bila Anda tidak boleh melihat nominal dan bukan pencatatnya.
    #[schema(required = true)]
    pub jumlah: Option<i64>,
    /// Tanggal uangnya diterima.
    #[schema(value_type = String, format = Date)]
    pub tanggal: Date,
    pub metode: Metode,
    pub status: StatusPembayaran,
    pub dicatat_oleh: String,
    #[schema(value_type = String, format = DateTime)]
    pub dicatat_pada: Timestamp,
    pub buatan_saya: bool,
    #[schema(required = true)]
    pub diputus_oleh: Option<String>,
    #[schema(required = true)]
    pub alasan: Option<String>,
    /// Misalnya KW-00012. Kosong bila belum pernah disahkan.
    #[schema(required = true)]
    pub kuitansi: Option<String>,
    pub ada_bukti: bool,
}

fn pembayaran_keluar(saya: &Anggota, p: PembayaranDb) -> Pembayaran {
    let buatan_saya = p.dicatat_oleh == saya.pengguna.id;
    Pembayaran {
        id: p.id,
        kontrak: p.kontrak_id,
        nama: p.nama,
        properti: p.properti_id,
        nomor: p.nomor,
        jumlah: (lihat_nominal(saya) || buatan_saya).then_some(p.jumlah),
        tanggal: p.tanggal,
        metode: p.metode.into(),
        status: p.status.into(),
        dicatat_oleh: p.pencatat,
        dicatat_pada: p.dicatat_pada,
        buatan_saya,
        diputus_oleh: p.pemutus,
        alasan: p.alasan,
        kuitansi: p.nomor_kuitansi.map(nomor_kuitansi),
        ada_bukti: p.berkas_id.is_some(),
    }
}

#[derive(Serialize, ToSchema)]
pub struct BukuKontrak {
    pub status: StatusBayar,
    #[schema(required = true)]
    pub tunggakan: Option<i64>,
    /// Semua yang belum dibayar, termasuk yang belum jatuh tempo.
    #[schema(required = true)]
    pub sisa: Option<i64>,
    /// Uang yang belum terpakai. Untuk yang sudah keluar, ini harus dikembalikan.
    #[schema(required = true)]
    pub saldo: Option<i64>,
    /// Dari yang terbaru.
    pub tagihan: Vec<Tagihan>,
    /// Dari yang terbaru.
    pub pembayaran: Vec<Pembayaran>,
    /// Petunjuk pembayaran dari owner, misalnya nomor rekening.
    pub cara_bayar: String,
    /// Pembayaran baru masih bisa dicatat.
    pub bisa_bayar: bool,
    /// Bukti transfer bisa diunggah.
    pub bisa_unggah: bool,
    /// Tanggal hari ini di lokasi kos.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
}

/// Semua tagihan dan pembayaran satu kontrak.
#[utoipa::path(get, path = "/organisasi/{organisasi}/kontrak/{kontrak}/tagihan", operation_id = "bukaTagihan",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), responses(
    (status = 200, body = BukuKontrak),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<BukuKontrak>, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let k = ruang
        .satu_kontrak(id, saya.lingkup())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .bangunan(k.properti_id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let (tagihan, bayar) = ruang.buku(id).await?;
    let pembayaran = ruang.pembayaran_kontrak(id, saya.lingkup()).await?;
    let p = posisi(&tagihan, &bayar, hari_ini);
    let nominal = lihat_nominal(&saya);
    let mut tagihan: Vec<Tagihan> = tagihan
        .into_iter()
        .zip(p.tagihan)
        .map(|(t, (status, denda, terbayar))| Tagihan {
            id: t.id,
            keluar: t.keluar,
            dari: t.dari,
            sampai: t.sampai,
            status,
            jumlah: nominal.then_some(t.jumlah),
            denda: nominal.then_some(denda),
            terbayar: nominal.then_some(terbayar),
            sisa: nominal.then_some(if status == StatusTagihan::Batal {
                0
            } else {
                t.jumlah + denda - terbayar
            }),
            denda_dihapus: t.denda_dihapus,
            alasan_batal: t.alasan_batal,
        })
        .collect();
    tagihan.reverse();
    Ok(Json(BukuKontrak {
        status: p.status,
        tunggakan: nominal.then_some(p.tunggakan),
        sisa: nominal.then_some(p.sisa),
        saldo: nominal.then_some(p.saldo),
        tagihan,
        pembayaran: pembayaran
            .into_iter()
            .map(|p| pembayaran_keluar(&saya, p))
            .collect(),
        cara_bayar: b.cara_bayar,
        bisa_bayar: bisa_bayar(&k),
        bisa_unggah: app.gudang.aktif(),
        hari_ini,
    }))
}

fn bisa_bayar(k: &KontrakDb) -> bool {
    matches!(k.status.0, Status::Aktif | Status::Selesai)
}

/// Semua yang menunggu keputusan owner, lalu yang terakhir dicatat.
#[utoipa::path(get, path = "/organisasi/{organisasi}/pembayaran", operation_id = "daftarPembayaran",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [Pembayaran]),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar_pembayaran(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<Pembayaran>>, Galat> {
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let semua = ruang.daftar_pembayaran(saya.lingkup()).await?;
    Ok(Json(
        semua
            .into_iter()
            .map(|p| pembayaran_keluar(&saya, p))
            .collect(),
    ))
}

// ── Mencatat ────────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianPembayaran {
    /// Dibuat sekali untuk setiap formulir. Permintaan dengan kunci yang sama
    /// hanya dicatat satu kali.
    kunci: Uuid,
    jumlah: i64,
    /// Tanggal uangnya diterima atau ditransfer.
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    metode: CaraBayar,
    /// Bukti transfer yang sudah diunggah. Wajib untuk penghuni.
    #[schema(required = true)]
    berkas: Option<Uuid>,
}

/// Catat pembayaran. Dari owner langsung sah. Setoran tunai dari penjaga dan
/// transfer dari penghuni menunggu pengesahan owner.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/pembayaran", operation_id = "catatPembayaran",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianPembayaran, responses(
    (status = 201, body = Dibuat, description = "Juga untuk kunci yang sudah pernah dipakai dengan isi yang sama"),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn catat(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianPembayaran>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini) = kunci_kontrak(&mut ruang, id, saya.lingkup()).await?;
    let metode = match isian.metode {
        CaraBayar::Tunai => MetodeDb::Tunai,
        CaraBayar::Transfer => MetodeDb::Transfer,
    };
    // Tombol yang tertekan dua kali. Kunci propertinya membuat keduanya bergiliran.
    if let Some(p) = ruang.pembayaran_berkunci(isian.kunci).await? {
        let sama = p.kontrak_id == id
            && p.dicatat_oleh == saya.pengguna.id
            && (p.jumlah, p.tanggal, p.metode) == (isian.jumlah, isian.tanggal, metode);
        return if sama {
            Ok((StatusCode::CREATED, Json(Dibuat { id: p.id })))
        } else {
            Err(Galat::Bentrok(
                "Pembayaran ini sudah tercatat. Muat ulang halaman untuk melihatnya.",
            ))
        };
    }
    if !bisa_bayar(&k) {
        return Err(Galat::Bentrok(
            "Kontrak ini tidak menerima pembayaran. Muat ulang halaman.",
        ));
    }
    match (saya.peran, metode) {
        (Peran::Penjaga, MetodeDb::Transfer) => {
            return Err(Galat::Isian(
                "metode",
                "Penjaga hanya mencatat uang tunai. Transfer dicatat owner atau penghuni.",
            ));
        }
        (Peran::Penghuni, MetodeDb::Tunai) => {
            return Err(Galat::Isian(
                "metode",
                "Pembayaran tunai dicatat oleh penjaga atau owner yang menerimanya.",
            ));
        }
        _ => {}
    }
    let jumlah = harga_sah("jumlah", isian.jumlah)?;
    if jumlah == 0 {
        return Err(Galat::Isian("jumlah", "Isi jumlah yang dibayar."));
    }
    let awal = k.mulai.min(hari_ini).saturating_sub(60.days());
    let tanggal = dalam_rentang("tanggal", isian.tanggal, awal, hari_ini)?;
    match isian.berkas {
        // Berkas orang lain, kontrak lain, atau yang sudah dipakai diperlakukan sama.
        Some(berkas) if !ruang.berkas_bebas(id).await?.contains(&berkas) => {
            return Err(Galat::Isian("berkas", "Unggah lagi buktinya."));
        }
        None if saya.peran == Peran::Penghuni => {
            return Err(Galat::Isian("berkas", "Lampirkan bukti transfernya."));
        }
        _ => {}
    }
    let sah = saya.peran == Peran::Owner;
    if !sah {
        let semua = ruang.pembayaran_kontrak(id, Lingkup::Semua).await?;
        let menunggu = semua
            .iter()
            .filter(|p| p.status == StatusPembayaranDb::Menunggu)
            .count();
        if menunggu >= BATAS_MENUNGGU {
            return Err(Galat::Bentrok(
                "Masih banyak pembayaran yang menunggu pengesahan. Hubungi pemilik kos.",
            ));
        }
    }
    let isi = IsiPembayaran {
        kunci: isian.kunci,
        jumlah,
        tanggal,
        metode,
        berkas: isian.berkas,
    };
    let pembayaran = ruang.catat_pembayaran(id, isi, sah).await?;
    if sah {
        ruang.terbitkan(id, hari_ini).await?;
    }
    let aksi = if sah {
        "pembayaran_dicatat"
    } else {
        "pembayaran_diajukan"
    };
    ruang.catat(aksi, &sebutan(&k.nomor, &b)).await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id: pembayaran })))
}

/// Pembayaran yang kontraknya sudah terkunci, beserta sebutan kamar dan hari ini.
async fn kunci_pembayaran(
    ruang: &mut Ruang,
    id: Uuid,
    lingkup: Lingkup,
) -> Result<(PembayaranDb, String, Date), Galat> {
    let p = ruang
        .satu_pembayaran(id, lingkup)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let (k, b, hari_ini) = kunci_kontrak(ruang, p.kontrak_id, lingkup).await?;
    // Dibaca ulang, karena bisa berubah selama menunggu kunci.
    let p = ruang
        .satu_pembayaran(id, lingkup)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok((p, sebutan(&k.nomor, &b), hari_ini))
}

const SUDAH_DIPUTUS: Galat =
    Galat::Bentrok("Pembayaran ini sudah ditolak atau dibatalkan. Muat ulang halaman.");

/// Aman ditekan dua kali. Yang sudah sah tetap sah dengan nomor kuitansi yang sama.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pembayaran/{pembayaran}/sahkan", operation_id = "sahkanPembayaran",
    params(("organisasi" = Uuid, Path), ("pembayaran" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn sahkan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (p, kamar, hari_ini) = kunci_pembayaran(&mut ruang, id, Lingkup::Semua).await?;
    match p.status {
        StatusPembayaranDb::Menunggu => {}
        StatusPembayaranDb::Sah => return Ok(StatusCode::NO_CONTENT),
        StatusPembayaranDb::Ditolak | StatusPembayaranDb::Batal => return Err(SUDAH_DIPUTUS),
    }
    ruang.sahkan_pembayaran(id).await?;
    ruang.terbitkan(p.kontrak_id, hari_ini).await?;
    ruang.catat("pembayaran_disahkan", &kamar).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBatalBayar {
    /// Boleh kosong hanya saat menarik ajuan sendiri.
    #[schema(required = true)]
    alasan: Option<String>,
}

/// Owner menolak ajuan atau membatalkan pembayaran yang sudah sah. Penjaga dan
/// penghuni hanya bisa menarik ajuannya sendiri yang belum disahkan.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pembayaran/{pembayaran}/batalkan", operation_id = "batalkanPembayaran",
    params(("organisasi" = Uuid, Path), ("pembayaran" = Uuid, Path)), request_body = IsianBatalBayar, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn batalkan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBatalBayar>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let (p, kamar, hari_ini) = kunci_pembayaran(&mut ruang, id, saya.lingkup()).await?;
    let sendiri = p.dicatat_oleh == saya.pengguna.id;
    if saya.peran != Peran::Owner && !sendiri {
        return Err(Galat::TidakDiizinkan);
    }
    let (status, aksi) = match p.status {
        StatusPembayaranDb::Menunggu if sendiri => {
            (StatusPembayaranDb::Batal, "pembayaran_ditarik")
        }
        StatusPembayaranDb::Menunggu => (StatusPembayaranDb::Ditolak, "pembayaran_ditolak"),
        StatusPembayaranDb::Sah if saya.peran == Peran::Owner => {
            (StatusPembayaranDb::Batal, "pembayaran_dibatalkan")
        }
        StatusPembayaranDb::Sah => {
            return Err(Galat::Bentrok(
                "Pembayaran ini sudah disahkan. Hanya owner yang bisa membatalkannya.",
            ));
        }
        StatusPembayaranDb::Ditolak | StatusPembayaranDb::Batal => return Err(SUDAH_DIPUTUS),
    };
    let alasan = match &isian.alasan {
        None if sendiri && p.status == StatusPembayaranDb::Menunggu => {
            "Ditarik oleh pencatatnya".to_owned()
        }
        a => keterangan_sah("alasan", a.as_deref().unwrap_or_default(), 200)?,
    };
    ruang.tutup_pembayaran(id, status, &alasan).await?;
    if p.status == StatusPembayaranDb::Sah {
        // Tagihan mendatang yang terbit karena pembayaran ini ikut disusun ulang.
        ruang
            .susun_ulang(p.kontrak_id, hari_ini, |t| t.dari > hari_ini)
            .await?;
    }
    ruang.catat(aksi, &kamar).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Kuitansi dan bukti ──────────────────────────────────────────────────────

/// Pembayaran yang nominalnya boleh dilihat pelaku.
async fn terlihat(ruang: &mut Ruang, saya: &Anggota, id: Uuid) -> Result<PembayaranDb, Galat> {
    let p = ruang
        .satu_pembayaran(id, saya.lingkup())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if lihat_nominal(saya) || p.dicatat_oleh == saya.pengguna.id {
        Ok(p)
    } else {
        Err(Galat::TidakDiizinkan)
    }
}

/// Browser tidak boleh menebak jenisnya atau menjalankan apa pun di dalamnya.
fn kirim_berkas(jenis: &str, nama: &str, isi: Vec<u8>) -> Result<Response, Galat> {
    Response::builder()
        .header(CONTENT_TYPE, jenis)
        .header(CONTENT_DISPOSITION, format!("inline; filename=\"{nama}\""))
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox")
        .body(Body::from(isi))
        .map_err(|e| Galat::Berkas(e.into()))
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/pembayaran/{pembayaran}/kuitansi", operation_id = "bukaKuitansi",
    params(("organisasi" = Uuid, Path), ("pembayaran" = Uuid, Path)), responses(
    (status = 200, body = IsiBerkas, content_type = "application/pdf"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat, description = "Belum disahkan"),
))]
pub async fn buka_kuitansi(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Response, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let p = terlihat(&mut ruang, &saya, id).await?;
    let Some(nomor) = p.nomor_kuitansi else {
        return Err(Galat::Bentrok(
            "Kuitansi tersedia setelah pembayarannya disahkan owner.",
        ));
    };
    let organisasi = ruang.nama_organisasi().await?;
    let isi = kuitansi::pdf(&Kuitansi {
        nomor,
        organisasi: &organisasi,
        properti: &p.nama_properti,
        kamar: &p.nomor,
        penghuni: &p.nama,
        jumlah: p.jumlah,
        tanggal: p.tanggal,
        metode: match p.metode {
            MetodeDb::Tunai => "Tunai",
            MetodeDb::Transfer => "Transfer",
            MetodeDb::Jaminan => "Dipotong dari uang jaminan",
        },
        pencatat: &p.pencatat,
        batal: p.alasan.as_deref(),
    });
    kirim_berkas(
        "application/pdf",
        &format!("{}.pdf", nomor_kuitansi(nomor)),
        isi,
    )
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/pembayaran/{pembayaran}/bukti", operation_id = "bukaBukti",
    params(("organisasi" = Uuid, Path), ("pembayaran" = Uuid, Path)), responses(
    (status = 200, body = IsiBerkas, content_type = "application/octet-stream"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_bukti(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Response, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let p = terlihat(&mut ruang, &saya, id).await?;
    let berkas = p.berkas_id.ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .satu_berkas(berkas)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    // Sambungan database tidak ditahan selama menunggu penyimpanan.
    drop(ruang);
    let isi = app
        .gudang
        .baca(&letak_berkas(saya.organisasi, b.id))
        .await
        .map_err(Galat::Berkas)?
        .ok_or(Galat::TidakDitemukan)?;
    let akhiran = b.jenis.rsplit('/').next().unwrap_or("bin");
    kirim_berkas(&b.jenis, &format!("bukti.{akhiran}"), isi)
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

/// Unggah bukti transfer. ID yang dikembalikan disebut saat mencatat pembayaran.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/berkas", operation_id = "unggahBukti",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)),
    request_body(content = IsiBerkas, content_type = "application/octet-stream", description = "JPEG, PNG, WebP, atau PDF, paling besar 4 MB"),
    responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn unggah(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    isi: Result<axum::body::Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, kontrak) = jalur;
    saya.wajib(&[Peran::Owner, Peran::Penghuni])?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .satu_kontrak(kontrak, saya.lingkup())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if !app.gudang.aktif() {
        return Err(Galat::Bentrok(
            "Unggah bukti belum tersedia. Hubungi pemilik kos.",
        ));
    }
    let isi = isi.map_err(|_| Galat::Isian("berkas", "Berkasnya paling besar 4 MB."))?;
    let jenis = jenis_berkas(&isi).ok_or(Galat::Isian(
        "berkas",
        "Pakai foto JPEG, PNG, WebP, atau berkas PDF.",
    ))?;
    if ruang.berkas_bebas(kontrak).await?.len() >= BATAS_MENUNGGU {
        return Err(Galat::Bentrok(
            "Terlalu banyak berkas yang diunggah hari ini. Coba lagi besok.",
        ));
    }
    let id = Uuid::now_v7();
    let ukuran = i32::try_from(isi.len()).unwrap_or(i32::MAX);
    // Dicatat lebih dulu. Bila unggahannya gagal, pembersihan harian yang membuangnya.
    ruang.buat_berkas(id, kontrak, jenis, ukuran).await?;
    ruang.simpan().await?;
    app.gudang
        .simpan(&letak_berkas(saya.organisasi, id), jenis, isi.to_vec())
        .await
        .map_err(Galat::Berkas)?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

// ── Mengoreksi tagihan ──────────────────────────────────────────────────────

/// Tagihan yang kontraknya sudah terkunci dan belum dibatalkan.
async fn kunci_tagihan(ruang: &mut Ruang, id: Uuid) -> Result<(TagihanDb, String, Date), Galat> {
    let t = ruang.satu_tagihan(id).await?.ok_or(Galat::TidakDitemukan)?;
    let (k, b, hari_ini) = kunci_kontrak(ruang, t.kontrak_id, Lingkup::Semua).await?;
    let t = ruang
        .satu_tagihan(id)
        .await?
        .filter(|t| t.alasan_batal.is_none())
        .ok_or(Galat::Bentrok(
            "Tagihan ini sudah berubah. Muat ulang halaman.",
        ))?;
    Ok((t, sebutan(&k.nomor, &b), hari_ini))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBatalTagihan {
    alasan: String,
}

/// Tagihannya tidak ditagih lagi. Uang yang sudah masuk dipakai untuk tagihan lain.
#[utoipa::path(post, path = "/organisasi/{organisasi}/tagihan/{tagihan}/batalkan", operation_id = "batalkanTagihan",
    params(("organisasi" = Uuid, Path), ("tagihan" = Uuid, Path)), request_body = IsianBatalTagihan, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn batalkan_tagihan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBatalTagihan>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (t, kamar, hari_ini) = kunci_tagihan(&mut ruang, id).await?;
    let alasan = keterangan_sah("alasan", &isian.alasan, 200)?;
    ruang.batalkan_tagihan(id, &alasan).await?;
    ruang.terbitkan(t.kontrak_id, hari_ini).await?;
    ruang.catat("tagihan_dibatalkan", &kamar).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/tagihan/{tagihan}/hapus-denda", operation_id = "hapusDenda",
    params(("organisasi" = Uuid, Path), ("tagihan" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn hapus_denda(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (t, kamar, hari_ini) = kunci_tagihan(&mut ruang, id).await?;
    ruang.hapus_denda(id).await?;
    ruang.terbitkan(t.kontrak_id, hari_ini).await?;
    ruang.catat("denda_dihapus", &kamar).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Aturan di properti ──────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, ToSchema)]
pub struct AturanTagihan {
    /// Hari setelah jatuh tempo sebelum denda mulai dihitung.
    pub tenggang_hari: i16,
    pub denda_per_hari: i64,
    /// Batas denda untuk satu tagihan.
    pub denda_maks: i64,
    /// Petunjuk pembayaran untuk penghuni, misalnya nomor rekening.
    pub cara_bayar: String,
}

/// Denda yang baru hanya berlaku untuk tagihan yang terbit setelah ini.
#[utoipa::path(put, path = "/organisasi/{organisasi}/properti/{properti}/aturan-tagihan", operation_id = "aturTagihan",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = AturanTagihan, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<AturanTagihan>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if !(0..=60).contains(&isian.tenggang_hari) {
        return Err(Galat::Isian("tenggang_hari", "Isi 0 sampai 60 hari."));
    }
    let aturan = Aturan {
        tenggang_hari: isian.tenggang_hari,
        denda_per_hari: harga_sah("denda_per_hari", isian.denda_per_hari)?,
        denda_maks: harga_sah("denda_maks", isian.denda_maks)?,
    };
    let cara_bayar = isian.cara_bayar.replace("\r\n", "\n").trim().to_owned();
    if cara_bayar.chars().count() > 500 || cara_bayar.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Galat::Isian("cara_bayar", "Paling banyak 500 huruf."));
    }
    ruang.atur_tagihan_properti(id, aturan, &cara_bayar).await?;
    ruang.catat("aturan_tagihan_diatur", &b.nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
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
