//! Bangunan kos. Hanya owner yang boleh mengubahnya. Penjaga melihat properti
//! tugasnya, dan harganya hanya terbaca bila owner mengizinkan.

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use jiff::{Timestamp, civil::Date};
use kos_db::{
    kontrak::Hunian as HunianDb,
    kos::{Barang as BarangDb, IsiKamar, IsiTipe, Kamar as KamarDb, TipeKamar as TipeDb},
    ruang::Ruang,
};
use kos_domain::akun::Peran;
use kos_domain::kontrak::{Status, Tahap, tahap};
use kos_domain::kos::{
    HARGA, JenisBarang, KAMAR_PER_LANTAI, KAMAR_PER_PROPERTI, LANTAI, LEBAR_CM, PANJANG_CM, Zona,
    baca_nomor, nomor_ganda, susun_kamar,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::{Dibuat, nama_sah},
    galat::IsiGalat,
    masuk::{Anggota, Isi, Jalur},
    notifikasi::Pengingat,
    organisasi::OWNER,
    perawatan::{HargaBarang, Perawatan, perawatan},
    tagihan::{AturanTagihan, StatusBayar, posisi},
};

/// Bangunan lama masih mungkin, salah ketik tahun tidak.
pub const TANGGAL_TERTUA: Date = jiff::civil::date(1950, 1, 1);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ZonaWaktu {
    Wib,
    Wita,
    Wit,
}

impl From<ZonaWaktu> for Zona {
    fn from(z: ZonaWaktu) -> Self {
        match z {
            ZonaWaktu::Wib => Self::Wib,
            ZonaWaktu::Wita => Self::Wita,
            ZonaWaktu::Wit => Self::Wit,
        }
    }
}

impl From<Zona> for ZonaWaktu {
    fn from(z: Zona) -> Self {
        match z {
            Zona::Wib => Self::Wib,
            Zona::Wita => Self::Wita,
            Zona::Wit => Self::Wit,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Jenis {
    Ac,
    Kipas,
    Kasur,
    Lemari,
    Meja,
    KamarMandi,
    Lampu,
}

impl From<Jenis> for JenisBarang {
    fn from(j: Jenis) -> Self {
        match j {
            Jenis::Ac => Self::Ac,
            Jenis::Kipas => Self::Kipas,
            Jenis::Kasur => Self::Kasur,
            Jenis::Lemari => Self::Lemari,
            Jenis::Meja => Self::Meja,
            Jenis::KamarMandi => Self::KamarMandi,
            Jenis::Lampu => Self::Lampu,
        }
    }
}

impl From<JenisBarang> for Jenis {
    fn from(j: JenisBarang) -> Self {
        match j {
            JenisBarang::Ac => Self::Ac,
            JenisBarang::Kipas => Self::Kipas,
            JenisBarang::Kasur => Self::Kasur,
            JenisBarang::Lemari => Self::Lemari,
            JenisBarang::Meja => Self::Meja,
            JenisBarang::KamarMandi => Self::KamarMandi,
            JenisBarang::Lampu => Self::Lampu,
        }
    }
}

// ── Pemeriksaan isian ───────────────────────────────────────────────────────

fn lantai_sah(kolom: &'static str, lantai: i16) -> Result<i16, Galat> {
    if LANTAI.contains(&lantai) {
        Ok(lantai)
    } else {
        Err(Galat::Isian(kolom, "Isi jumlah lantai 1 sampai 6."))
    }
}

pub fn harga_sah(kolom: &'static str, harga: i64) -> Result<i64, Galat> {
    if HARGA.contains(&harga) {
        Ok(harga)
    } else {
        Err(Galat::Isian(
            kolom,
            "Isi harga dengan angka, paling banyak Rp1.000.000.000.",
        ))
    }
}

fn tipe_sah(
    nama: String,
    lebar_cm: i32,
    panjang_cm: i32,
    harga: i64,
    barang: Vec<Jenis>,
) -> Result<IsiTipe, Galat> {
    if !LEBAR_CM.contains(&lebar_cm) {
        return Err(Galat::Isian("lebar_cm", "Isi lebar 2,4 sampai 6 meter."));
    }
    if !PANJANG_CM.contains(&panjang_cm) {
        return Err(Galat::Isian(
            "panjang_cm",
            "Isi panjang 2,4 sampai 7 meter.",
        ));
    }
    let harga = harga_sah("harga", harga)?;
    let mut barang: Vec<JenisBarang> = barang.into_iter().map(Into::into).collect();
    barang.sort_unstable();
    barang.dedup();
    Ok(IsiTipe {
        nama,
        lebar_cm,
        panjang_cm,
        harga,
        barang,
    })
}

fn nama_tipe_ganda(e: sqlx::Error) -> Galat {
    ganda(e, "nama", "Sudah ada tipe kamar dengan nama ini.")
}

fn nama_properti_ganda(e: sqlx::Error) -> Galat {
    ganda(e, "nama", "Sudah ada properti dengan nama ini.")
}

fn nomor_kamar_ganda(e: sqlx::Error) -> Galat {
    ganda(e, "nomor", "Nomor ini sudah dipakai kamar lain.")
}

fn ganda(e: sqlx::Error, kolom: &'static str, pesan: &'static str) -> Galat {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => Galat::Isian(kolom, pesan),
        _ => e.into(),
    }
}

fn tanggal_sah(kolom: &'static str, tanggal: Date, hari_ini: Date) -> Result<Date, Galat> {
    if tanggal > hari_ini {
        return Err(Galat::Isian(
            kolom,
            "Tanggalnya belum lewat. Isi hari ini atau sebelumnya.",
        ));
    }
    if tanggal < TANGGAL_TERTUA {
        return Err(Galat::Isian(kolom, "Periksa lagi tahunnya."));
    }
    Ok(tanggal)
}

// ── Properti ────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct Properti {
    pub id: Uuid,
    pub nama: String,
    pub jumlah_lantai: i16,
    /// Tanpa kamar yang diarsipkan.
    pub jumlah_kamar: i64,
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
                jumlah_lantai: p.jumlah_lantai,
                jumlah_kamar: p.jumlah_kamar,
            })
            .collect(),
    ))
}

/// Panduan awal: satu tipe kamar, dan jumlah kamar yang sama di setiap lantai.
#[derive(Deserialize, ToSchema)]
pub struct IsianBangunan {
    nama: String,
    zona_waktu: ZonaWaktu,
    jumlah_lantai: i16,
    kamar_per_lantai: i16,
    lebar_cm: i32,
    panjang_cm: i32,
    /// Rupiah per bulan.
    harga: i64,
    barang: Vec<Jenis>,
}

/// Batas jumlah kamar menurut paket kosnya.
pub async fn periksa_batas_kamar(
    ruang: &mut Ruang,
    saya: &Anggota,
    tambah: usize,
) -> Result<(), Galat> {
    if ruang.muat_kamar(saya.langganan.paket, tambah).await? {
        Ok(())
    } else {
        Err(Galat::BatasPaket(
            "Paket Gratis paling banyak 5 kamar. Pilih paket Dasar atau Pro di halaman Langganan.",
        ))
    }
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/properti", operation_id = "buatProperti",
    params(("organisasi" = Uuid, Path)), request_body = IsianBangunan, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat_properti(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianBangunan>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    saya.wajib(OWNER)?;
    let nama = nama_sah("nama", &isian.nama)?;
    let lantai = lantai_sah("jumlah_lantai", isian.jumlah_lantai)?;
    if !KAMAR_PER_LANTAI.contains(&isian.kamar_per_lantai) {
        return Err(Galat::Isian(
            "kamar_per_lantai",
            "Isi 0 sampai 30 kamar per lantai.",
        ));
    }
    let tipe = tipe_sah(
        "Standar".to_owned(),
        isian.lebar_cm,
        isian.panjang_cm,
        isian.harga,
        isian.barang,
    )?;
    let kamar = susun_kamar(lantai, isian.kamar_per_lantai);
    if kamar.len() > KAMAR_PER_PROPERTI {
        return Err(Galat::Isian(
            "kamar_per_lantai",
            "Satu properti paling banyak 100 kamar.",
        ));
    }
    let zona = Zona::from(isian.zona_waktu);

    let mut ruang = saya.ruang(&app).await?;
    periksa_batas_kamar(&mut ruang, &saya, kamar.len()).await?;
    let id = ruang
        .buat_properti(&nama, zona, lantai)
        .await
        .map_err(nama_properti_ganda)?;
    let tipe = ruang.buat_tipe(id, &tipe).await?;
    ruang
        .tambah_kamar(id, tipe, &kamar, zona.tanggal(Timestamp::now()))
        .await?;
    ruang
        .catat(
            "properti_dibuat",
            &format!("{nama} dengan {} kamar", kamar.len()),
        )
        .await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

#[derive(Serialize, ToSchema)]
pub struct TipeKamar {
    pub id: Uuid,
    pub nama: String,
    pub lebar_cm: i32,
    pub panjang_cm: i32,
    /// Rupiah per bulan. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga: Option<i64>,
    pub barang: Vec<Jenis>,
}

#[derive(Serialize, ToSchema)]
pub struct Kamar {
    pub id: Uuid,
    pub tipe: Uuid,
    pub nomor: String,
    pub lantai: i16,
    /// Harga yang berlaku. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga: Option<i64>,
    pub diarsipkan: bool,
    /// Kosong untuk kamar di arsip, dan untuk kamar yang bukan milik penghuni yang membukanya.
    #[schema(required = true)]
    pub hunian: Option<Hunian>,
    /// Kontrak yang berjalan atau akan mulai.
    #[schema(required = true)]
    pub kontrak: Option<Uuid>,
    #[schema(required = true)]
    pub penghuni: Option<String>,
    /// Kosong bila kamarnya tidak punya penghuni.
    #[schema(required = true)]
    pub pembayaran: Option<StatusBayar>,
    /// Yang belum selesai. Penghuni hanya menghitung laporannya sendiri.
    pub keluhan: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Hunian {
    Kosong,
    /// Penghuninya belum masuk.
    Dipesan,
    Terisi,
    AkanKosong,
}

impl From<Tahap> for Hunian {
    fn from(t: Tahap) -> Self {
        match t {
            Tahap::AkanMasuk => Self::Dipesan,
            Tahap::Aktif => Self::Terisi,
            Tahap::AkanKeluar => Self::AkanKosong,
            Tahap::Usulan | Tahap::Selesai | Tahap::Batal => Self::Kosong,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Bangunan {
    pub id: Uuid,
    pub nama: String,
    pub zona_waktu: ZonaWaktu,
    pub jumlah_lantai: i16,
    /// Hanya untuk owner.
    #[schema(required = true)]
    pub aturan_tagihan: Option<AturanTagihan>,
    /// Jadwal pengingat tagihan. Hanya untuk owner.
    #[schema(required = true)]
    pub pengingat: Option<Pengingat>,
    /// Harga barang baru untuk saran ganti. Hanya untuk owner.
    #[schema(required = true)]
    pub harga_barang: Option<Vec<HargaBarang>>,
    pub tipe: Vec<TipeKamar>,
    /// Urut lantai lalu nomor, termasuk kamar yang diarsipkan.
    pub kamar: Vec<Kamar>,
}

fn tipe_keluar(saya: &Anggota, t: TipeDb) -> TipeKamar {
    TipeKamar {
        id: t.id,
        nama: t.nama,
        lebar_cm: t.lebar_cm,
        panjang_cm: t.panjang_cm,
        harga: saya.lihat_nominal.then_some(t.harga),
        barang: t.barang.0.into_iter().map(Into::into).collect(),
    }
}

/// Satu properti beserta tipe dan kamarnya.
///
/// Penghuni menerima kamarnya sendiri. Kamar lain hanya dikirim ukuran dan
/// letaknya supaya bangunannya bisa digambar, tanpa nomor, tipe, dan status.
#[utoipa::path(get, path = "/organisasi/{organisasi}/properti/{properti}", operation_id = "bukaProperti",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), responses(
    (status = 200, body = Bangunan),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_properti(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<Bangunan>, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let sendiri = saya.peran == Peran::Penghuni;
    let b = ruang
        .bangunan(id, saya.batas_properti().filter(|_| !sendiri))
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let tipe = ruang.tipe_kamar(id).await?;
    let kamar = ruang.kamar(id).await?;
    let hunian = ruang.hunian(id).await?;
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let bayar: HashMap<Uuid, StatusBayar> = ruang
        .semua_buku(Some(id))
        .await?
        .iter()
        .map(|(k, (t, b))| (*k, posisi(t, b, hari_ini).status))
        .collect();
    let keluhan: HashMap<Uuid, i64> = ruang
        .keluhan_kamar(id, sendiri)
        .await?
        .into_iter()
        .collect();
    if sendiri {
        let milik: Vec<Uuid> = hunian
            .iter()
            .filter(|h| h.keanggotaan_id == Some(saya.id))
            .map(|h| h.kamar_id)
            .collect();
        if milik.is_empty() {
            return Err(Galat::TidakDitemukan);
        }
        let mut samar = samarkan(&saya, b, tipe, kamar, &hunian, &milik, &bayar);
        for k in &mut samar.kamar {
            k.keluhan = keluhan.get(&k.id).copied().unwrap_or(0);
        }
        return Ok(Json(samar));
    }
    let harga_barang = if saya.peran == Peran::Owner {
        let harga = ruang.harga_barang(Some(id)).await?;
        Some(
            harga
                .into_iter()
                .map(|(_, jenis, harga)| HargaBarang {
                    jenis: jenis.into(),
                    harga,
                })
                .collect(),
        )
    } else {
        None
    };
    Ok(Json(Bangunan {
        harga_barang,
        id: b.id,
        nama: b.nama,
        zona_waktu: b.zona_waktu.0.into(),
        jumlah_lantai: b.jumlah_lantai,
        aturan_tagihan: (saya.peran == Peran::Owner).then_some(AturanTagihan {
            tenggang_hari: b.tenggang_hari,
            denda_per_hari: b.denda_per_hari,
            denda_maks: b.denda_maks,
            cara_bayar: b.cara_bayar,
        }),
        pengingat: (saya.peran == Peran::Owner).then_some(Pengingat {
            hari: b.ingatkan_hari,
            jam: b.ingatkan_jam,
        }),
        kamar: kamar
            .into_iter()
            .map(|k| {
                let h = hunian.iter().find(|h| h.kamar_id == k.id);
                let harga = k
                    .harga_khusus
                    .or_else(|| tipe.iter().find(|t| t.id == k.tipe_id).map(|t| t.harga));
                Kamar {
                    keluhan: keluhan.get(&k.id).copied().unwrap_or(0),
                    id: k.id,
                    tipe: k.tipe_id,
                    nomor: k.nomor,
                    lantai: k.lantai,
                    harga: harga.filter(|_| saya.lihat_nominal),
                    diarsipkan: k.diarsipkan,
                    hunian: (!k.diarsipkan).then(|| status_hunian(h, hari_ini)),
                    kontrak: h.map(|h| h.kontrak),
                    penghuni: h.map(|h| h.nama.clone()),
                    pembayaran: status_bayar(h, &bayar),
                }
            })
            .collect(),
        tipe: tipe.into_iter().map(|t| tipe_keluar(&saya, t)).collect(),
    }))
}

/// Penghuni yang belum punya tagihan tidak punya yang harus dibayar.
fn status_bayar(h: Option<&HunianDb>, bayar: &HashMap<Uuid, StatusBayar>) -> Option<StatusBayar> {
    h.map(|h| bayar.get(&h.kontrak).copied().unwrap_or(StatusBayar::Lunas))
}

fn status_hunian(h: Option<&HunianDb>, hari_ini: Date) -> Hunian {
    h.map_or(Hunian::Kosong, |h| {
        tahap(Status::Aktif, h.mulai, h.rencana_keluar, hari_ini).into()
    })
}

/// Bangunan untuk penghuni. ID kamar dan tipe lain diganti nomor urut, supaya
/// tidak ada yang bisa dipakai untuk mencari tahu isinya.
fn samarkan(
    saya: &Anggota,
    b: kos_db::kos::Bangunan,
    tipe: Vec<TipeDb>,
    kamar: Vec<KamarDb>,
    hunian: &[HunianDb],
    milik: &[Uuid],
    bayar: &HashMap<Uuid, StatusBayar>,
) -> Bangunan {
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let samar = |i: usize| Uuid::from_u128(i as u128 + 1);
    let urutan = |id: Uuid| tipe.iter().position(|t| t.id == id).unwrap_or_default();
    let kamar: Vec<Kamar> = kamar
        .into_iter()
        .filter(|k| !k.diarsipkan)
        .enumerate()
        .map(|(i, k)| {
            let sendiri = milik.contains(&k.id);
            let h = hunian.iter().find(|h| sendiri && h.kamar_id == k.id);
            Kamar {
                keluhan: 0,
                id: if sendiri { k.id } else { samar(i) },
                tipe: if sendiri {
                    k.tipe_id
                } else {
                    samar(urutan(k.tipe_id))
                },
                nomor: if sendiri { k.nomor } else { String::new() },
                lantai: k.lantai,
                harga: None,
                diarsipkan: false,
                hunian: h.map(|h| status_hunian(Some(h), hari_ini)),
                kontrak: h.map(|h| h.kontrak),
                penghuni: h.map(|h| h.nama.clone()),
                pembayaran: status_bayar(h, bayar),
            }
        })
        .collect();
    let ukuran = tipe.iter().enumerate().map(|(i, t)| TipeKamar {
        id: samar(i),
        nama: String::new(),
        lebar_cm: t.lebar_cm,
        panjang_cm: t.panjang_cm,
        harga: None,
        barang: Vec::new(),
    });
    let mut tipe_dikirim: Vec<TipeKamar> = ukuran.collect();
    tipe_dikirim.extend(tipe.into_iter().map(|t| tipe_keluar(saya, t)));
    // Tipe yang tidak dipakai kamar mana pun di jawaban ini tidak perlu diketahui.
    tipe_dikirim.retain(|t| kamar.iter().any(|k| k.tipe == t.id));
    Bangunan {
        id: b.id,
        nama: b.nama,
        zona_waktu: b.zona_waktu.0.into(),
        jumlah_lantai: b.jumlah_lantai,
        aturan_tagihan: None,
        pengingat: None,
        harga_barang: None,
        tipe: tipe_dikirim,
        kamar,
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianProperti {
    nama: String,
    zona_waktu: ZonaWaktu,
    jumlah_lantai: i16,
}

#[utoipa::path(put, path = "/organisasi/{organisasi}/properti/{properti}", operation_id = "aturProperti",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = IsianProperti, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_properti(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianProperti>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .kunci_bangunan(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let nama = nama_sah("nama", &isian.nama)?;
    let lantai = lantai_sah("jumlah_lantai", isian.jumlah_lantai)?;
    let tertinggi = aktif(&ruang.kamar(id).await?).map(|k| k.lantai).max();
    if let Some(tertinggi) = tertinggi.filter(|t| *t > lantai) {
        return Err(Galat::IsianRinci(
            "jumlah_lantai",
            format!("Masih ada kamar di lantai {tertinggi}. Pindahkan atau arsipkan dulu."),
        ));
    }
    ruang
        .atur_properti(id, &nama, isian.zona_waktu.into(), lantai)
        .await
        .map_err(nama_properti_ganda)?;
    ruang.catat("properti_diatur", &nama).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn aktif(kamar: &[KamarDb]) -> impl Iterator<Item = &KamarDb> {
    kamar.iter().filter(|k| !k.diarsipkan)
}

// ── Tipe kamar ──────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianTipe {
    nama: String,
    lebar_cm: i32,
    panjang_cm: i32,
    /// Rupiah per bulan.
    harga: i64,
    barang: Vec<Jenis>,
}

impl IsianTipe {
    fn periksa(self) -> Result<IsiTipe, Galat> {
        let nama = nama_sah("nama", &self.nama)?;
        tipe_sah(
            nama,
            self.lebar_cm,
            self.panjang_cm,
            self.harga,
            self.barang,
        )
    }
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/properti/{properti}/tipe", operation_id = "buatTipe",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = IsianTipe, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat_tipe(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianTipe>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, properti) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let isi = isian.periksa()?;
    let id = ruang
        .buat_tipe(properti, &isi)
        .await
        .map_err(nama_tipe_ganda)?;
    ruang
        .catat("tipe_dibuat", &format!("{} di {}", isi.nama, b.nama))
        .await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

/// Tipe beserta propertinya, dalam keadaan terkunci.
async fn kunci_tipe(ruang: &mut Ruang, id: Uuid) -> Result<(TipeDb, kos_db::kos::Bangunan), Galat> {
    let tipe = ruang.satu_tipe(id).await?.ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .kunci_bangunan(tipe.properti_id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok((tipe, b))
}

/// Barang di kamar bertipe ini ikut disesuaikan. Yang dilepas tetap tercatat.
#[utoipa::path(put, path = "/organisasi/{organisasi}/tipe/{tipe}", operation_id = "aturTipe",
    params(("organisasi" = Uuid, Path), ("tipe" = Uuid, Path)), request_body = IsianTipe, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_tipe(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianTipe>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (_, b) = kunci_tipe(&mut ruang, id).await?;
    let isi = isian.periksa()?;
    ruang
        .atur_tipe(id, &isi, b.zona_waktu.0.tanggal(Timestamp::now()))
        .await
        .map_err(nama_tipe_ganda)?;
    ruang
        .catat("tipe_diatur", &format!("{} di {}", isi.nama, b.nama))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/organisasi/{organisasi}/tipe/{tipe}", operation_id = "hapusTipe",
    params(("organisasi" = Uuid, Path), ("tipe" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn hapus_tipe(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (tipe, b) = kunci_tipe(&mut ruang, id).await?;
    if !ruang.hapus_tipe(id).await? {
        return Err(Galat::Bentrok(
            "Tipe ini masih dipakai kamar, termasuk kamar yang diarsipkan.",
        ));
    }
    ruang
        .catat("tipe_dihapus", &format!("{} di {}", tipe.nama, b.nama))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Kamar ───────────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianKamarBaru {
    lantai: i16,
    tipe: Uuid,
    /// Satu atau beberapa nomor sekaligus.
    daftar_nomor: Vec<String>,
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/properti/{properti}/kamar", operation_id = "tambahKamar",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path)), request_body = IsianKamarBaru, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn tambah_kamar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianKamarBaru>,
) -> Result<StatusCode, Galat> {
    const KOLOM: &str = "daftar_nomor";
    let (_, properti) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    tipe_milik(&mut ruang, isian.tipe, properti).await?;
    lantai_ada("lantai", isian.lantai, b.jumlah_lantai)?;
    let nomor = isian
        .daftar_nomor
        .iter()
        .map(|n| nomor_sah(KOLOM, n))
        .collect::<Result<Vec<_>, _>>()?;
    if nomor.is_empty() {
        return Err(Galat::Isian(KOLOM, "Isi paling sedikit satu nomor kamar."));
    }
    if let Some(n) = nomor_ganda(&nomor) {
        return Err(Galat::IsianRinci(
            KOLOM,
            format!("Nomor {n} ditulis lebih dari sekali."),
        ));
    }
    let ada = ruang.kamar(properti).await?;
    if let Some(n) = nomor
        .iter()
        .find(|n| aktif(&ada).any(|k| k.nomor.eq_ignore_ascii_case(n)))
    {
        return Err(Galat::IsianRinci(
            KOLOM,
            format!("Nomor {n} sudah dipakai kamar lain."),
        ));
    }
    if aktif(&ada).count() + nomor.len() > KAMAR_PER_PROPERTI {
        return Err(Galat::Isian(
            KOLOM,
            "Satu properti paling banyak 100 kamar.",
        ));
    }
    periksa_batas_kamar(&mut ruang, &saya, nomor.len()).await?;
    let sasaran = format!("{} di {}", nomor.join(", "), b.nama);
    let kamar: Vec<_> = nomor.into_iter().map(|n| (isian.lantai, n)).collect();
    ruang
        .tambah_kamar(
            properti,
            isian.tipe,
            &kamar,
            b.zona_waktu.0.tanggal(Timestamp::now()),
        )
        .await?;
    ruang.catat("kamar_ditambah", &sasaran).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn nomor_sah(kolom: &'static str, teks: &str) -> Result<String, Galat> {
    baca_nomor(teks).ok_or(Galat::Isian(
        kolom,
        "Nomor kamar 1 sampai 10 huruf, angka, atau tanda hubung. Contoh: 102 atau A-1.",
    ))
}

pub fn lantai_ada(kolom: &'static str, lantai: i16, jumlah: i16) -> Result<(), Galat> {
    if (1..=jumlah).contains(&lantai) {
        Ok(())
    } else {
        Err(Galat::IsianRinci(
            kolom,
            format!("Properti ini hanya punya {jumlah} lantai."),
        ))
    }
}

/// Tipe milik properti lain diperlakukan seperti tipe yang tidak ada.
async fn tipe_milik(ruang: &mut Ruang, tipe: Uuid, properti: Uuid) -> Result<TipeDb, Galat> {
    ruang
        .satu_tipe(tipe)
        .await?
        .filter(|t| t.properti_id == properti)
        .ok_or(Galat::TidakDitemukan)
}

#[derive(Serialize, ToSchema)]
pub struct Barang {
    pub id: Uuid,
    pub jenis: Jenis,
    /// Kosong bila belum diisi owner.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub dipasang: Option<Date>,
    /// Kosong bila masih terpasang.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub dilepas: Option<Date>,
    /// Kosong untuk penghuni.
    #[schema(required = true)]
    pub perawatan: Option<Perawatan>,
}

#[derive(Serialize, ToSchema)]
pub struct RincianKamar {
    pub id: Uuid,
    pub nomor: String,
    pub lantai: i16,
    pub diarsipkan: bool,
    /// Harga yang berlaku. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga: Option<i64>,
    /// Kosong bila mengikuti harga tipe, atau Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga_khusus: Option<i64>,
    pub tipe: TipeKamar,
    /// Yang masih terpasang lebih dulu, lalu yang sudah dilepas.
    pub barang: Vec<Barang>,
    /// Foto dan nota bisa diunggah.
    pub bisa_unggah: bool,
    /// Tanggal hari ini di lokasi kos.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/kamar/{kamar}", operation_id = "bukaKamar",
    params(("organisasi" = Uuid, Path), ("kamar" = Uuid, Path)), responses(
    (status = 200, body = RincianKamar),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka_kamar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<RincianKamar>, Galat> {
    let (_, id) = jalur;
    let mut ruang = saya.ruang(&app).await?;
    let sendiri = saya.peran == Peran::Penghuni;
    let k = ruang
        .satu_kamar(id, saya.batas_properti().filter(|_| !sendiri))
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if sendiri {
        let hunian = ruang.hunian(k.properti_id).await?;
        if !hunian
            .iter()
            .any(|h| h.kamar_id == id && h.keanggotaan_id == Some(saya.id))
        {
            return Err(Galat::TidakDitemukan);
        }
    }
    let b = ruang
        .bangunan(k.properti_id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let tipe = ruang
        .satu_tipe(k.tipe_id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let barang = ruang.barang(id).await?;
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let mut riwayat = if sendiri {
        HashMap::new()
    } else {
        let daftar: Vec<_> = barang.iter().map(|b| (b.id, b.jenis.0)).collect();
        perawatan(&mut ruang, k.properti_id, &daftar, hari_ini).await?
    };
    Ok(Json(RincianKamar {
        id: k.id,
        nomor: k.nomor,
        lantai: k.lantai,
        diarsipkan: k.diarsipkan,
        harga: saya
            .lihat_nominal
            .then_some(k.harga_khusus.unwrap_or(tipe.harga)),
        harga_khusus: k.harga_khusus.filter(|_| saya.lihat_nominal),
        tipe: tipe_keluar(&saya, tipe),
        barang: barang
            .into_iter()
            .map(|b| Barang {
                perawatan: riwayat.remove(&b.id),
                id: b.id,
                jenis: b.jenis.0.into(),
                dipasang: b.dipasang,
                dilepas: b.dilepas,
            })
            .collect(),
        bisa_unggah: app.gudang.aktif(),
        hari_ini,
    }))
}

/// Kamar beserta propertinya, dalam keadaan terkunci.
pub async fn kunci_kamar(
    ruang: &mut Ruang,
    id: Uuid,
) -> Result<(KamarDb, kos_db::kos::Bangunan), Galat> {
    let k = ruang
        .satu_kamar(id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .kunci_bangunan(k.properti_id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    // Dibaca ulang, karena bisa berubah selama menunggu kunci.
    let k = ruang
        .satu_kamar(id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok((k, b))
}

pub const DI_ARSIP: Galat =
    Galat::Bentrok("Kamar ini ada di arsip. Pulihkan dulu sebelum mengubahnya.");

#[derive(Deserialize, ToSchema)]
pub struct IsianKamar {
    nomor: String,
    lantai: i16,
    tipe: Uuid,
    /// Kosong berarti mengikuti harga tipe.
    #[schema(required = true)]
    harga_khusus: Option<i64>,
}

#[utoipa::path(put, path = "/organisasi/{organisasi}/kamar/{kamar}", operation_id = "aturKamar",
    params(("organisasi" = Uuid, Path), ("kamar" = Uuid, Path)), request_body = IsianKamar, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_kamar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianKamar>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b) = kunci_kamar(&mut ruang, id).await?;
    if k.diarsipkan {
        return Err(DI_ARSIP);
    }
    tipe_milik(&mut ruang, isian.tipe, k.properti_id).await?;
    lantai_ada("lantai", isian.lantai, b.jumlah_lantai)?;
    let isi = IsiKamar {
        nomor: nomor_sah("nomor", &isian.nomor)?,
        lantai: isian.lantai,
        tipe: isian.tipe,
        harga_khusus: isian
            .harga_khusus
            .map(|h| harga_sah("harga_khusus", h))
            .transpose()?,
    };
    ruang
        .atur_kamar(id, &isi, b.zona_waktu.0.tanggal(Timestamp::now()))
        .await
        .map_err(nomor_kamar_ganda)?;
    ruang
        .catat("kamar_diatur", &format!("{} di {}", isi.nomor, b.nama))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianArsip {
    diarsipkan: bool,
}

/// Arsipkan atau pulihkan kamar. Kamar tidak pernah dihapus.
#[utoipa::path(put, path = "/organisasi/{organisasi}/kamar/{kamar}/arsip", operation_id = "arsipkanKamar",
    params(("organisasi" = Uuid, Path), ("kamar" = Uuid, Path)), request_body = IsianArsip, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn arsipkan_kamar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianArsip>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b) = kunci_kamar(&mut ruang, id).await?;
    if k.diarsipkan == isian.diarsipkan {
        return Ok(StatusCode::NO_CONTENT);
    }
    if isian.diarsipkan {
        if ruang.kamar_dipakai(id).await? {
            return Err(Galat::Bentrok(
                "Kamar ini masih punya penghuni atau usulan. Selesaikan dulu sebelum mengarsipkan.",
            ));
        }
        ruang.arsipkan_kamar(id).await?;
    } else {
        if saya.terkunci {
            return Err(Galat::LanggananBerakhir);
        }
        periksa_batas_kamar(&mut ruang, &saya, 1).await?;
        let ada = ruang.kamar(k.properti_id).await?;
        if aktif(&ada).any(|a| a.nomor.eq_ignore_ascii_case(&k.nomor)) {
            return Err(Galat::Bentrok(
                "Nomornya sudah dipakai kamar lain. Ganti nomor kamar itu dulu.",
            ));
        }
        if aktif(&ada).count() >= KAMAR_PER_PROPERTI {
            return Err(Galat::Bentrok("Satu properti paling banyak 100 kamar."));
        }
        if k.lantai > b.jumlah_lantai {
            return Err(Galat::Bentrok(
                "Lantainya sudah tidak ada. Tambah jumlah lantai di pengaturan dulu.",
            ));
        }
        ruang
            .pulihkan_kamar(id, b.zona_waktu.0.tanggal(Timestamp::now()))
            .await?;
    }
    let aksi = if isian.diarsipkan {
        "kamar_diarsipkan"
    } else {
        "kamar_dipulihkan"
    };
    ruang
        .catat(aksi, &format!("{} di {}", k.nomor, b.nama))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Barang ──────────────────────────────────────────────────────────────────

/// Barang yang masih terpasang, tanggal hari ini di lokasinya, dan sebutannya di riwayat.
///
/// `anggota` membatasi ke properti yang ditugaskan kepadanya.
pub async fn kunci_barang(
    ruang: &mut Ruang,
    id: Uuid,
    anggota: Option<Uuid>,
) -> Result<(BarangDb, KamarDb, Date, String), Galat> {
    let barang = ruang.satu_barang(id).await?.ok_or(Galat::TidakDitemukan)?;
    let k = ruang
        .satu_kamar(barang.kamar_id, anggota)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .bangunan(k.properti_id, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if k.diarsipkan {
        return Err(DI_ARSIP);
    }
    if barang.dilepas.is_some() {
        return Err(Galat::Bentrok(
            "Barang ini sudah dilepas. Muat ulang halaman.",
        ));
    }
    let sebutan = format!("{} kamar {} di {}", barang.jenis.0.nama(), k.nomor, b.nama);
    Ok((barang, k, b.zona_waktu.0.tanggal(Timestamp::now()), sebutan))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBarang {
    #[schema(required = true, value_type = Option<String>, format = Date)]
    dipasang: Option<Date>,
}

/// Isi atau betulkan tanggal pasang.
#[utoipa::path(put, path = "/organisasi/{organisasi}/barang/{barang}", operation_id = "aturBarang",
    params(("organisasi" = Uuid, Path), ("barang" = Uuid, Path)), request_body = IsianBarang, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_barang(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBarang>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (_, _, hari_ini, sebutan) = kunci_barang(&mut ruang, id, None).await?;
    let dipasang = isian
        .dipasang
        .map(|t| tanggal_sah("dipasang", t, hari_ini))
        .transpose()?;
    ruang.atur_barang(id, dipasang).await?;
    ruang.catat("barang_diatur", &sebutan).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianGanti {
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
}

/// Ganti dengan barang baru sejenis. Barang lama tetap ada di riwayat kamar.
#[utoipa::path(post, path = "/organisasi/{organisasi}/barang/{barang}/ganti", operation_id = "gantiBarang",
    params(("organisasi" = Uuid, Path), ("barang" = Uuid, Path)), request_body = IsianGanti, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn ganti_barang(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianGanti>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, lama) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (barang, _, hari_ini, sebutan) = kunci_barang(&mut ruang, lama, None).await?;
    let tanggal = tanggal_sah("tanggal", isian.tanggal, hari_ini)?;
    if barang.dipasang.is_some_and(|d| tanggal < d) {
        return Err(Galat::Isian(
            "tanggal",
            "Tanggal ganti tidak boleh sebelum barang lama dipasang.",
        ));
    }
    let id = ruang.ganti_barang(&barang, tanggal).await?;
    ruang.catat("barang_diganti", &sebutan).await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}
