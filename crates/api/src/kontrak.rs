//! Penghuni dan kontraknya. Owner menentukan, penjaga mengusulkan, dan penghuni
//! hanya membaca kontraknya sendiri.

use axum::{Json, extract::State, http::StatusCode};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{
    akun::PeranDb,
    kontrak::{IsiKontrak, IsiPenghuni, Ketentuan as KetentuanDb, Kontrak as KontrakDb, Lingkup},
    kos::{Bangunan, Kamar as KamarDb},
    ruang::Ruang,
    tagihan::{IsiPembayaran, Metode, Tagihan},
};
use kos_domain::{
    akun::{Identitas, Peran},
    kontrak::{
        PERIODE, Status, Tahap as TahapDomain, VERSI_PERSETUJUAN, hitung_jaminan, ketentuan_pada,
        tahap,
    },
    tagihan::{Jadwal, Ketentuan as KetentuanTagihan, hitung},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::{Dibuat, nama_sah},
    galat::IsiGalat,
    kos::{DI_ARSIP, Jenis, TANGGAL_TERTUA, harga_sah, kunci_kamar},
    masuk::{Anggota, Isi, Jalur},
    organisasi::{OWNER, PENGELOLA, UndanganBaru},
    rahasia,
};

const TERISI: Galat = Galat::Bentrok("Kamar ini sudah punya penghuni. Akhiri kontraknya dulu.");
const BUKAN_AKTIF: Galat = Galat::Bentrok("Kontrak ini tidak sedang berjalan. Muat ulang halaman.");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tahap {
    /// Diajukan penjaga, menunggu persetujuan owner.
    Usulan,
    AkanMasuk,
    Aktif,
    AkanKeluar,
    Selesai,
    Batal,
}

impl From<TahapDomain> for Tahap {
    fn from(t: TahapDomain) -> Self {
        match t {
            TahapDomain::Usulan => Self::Usulan,
            TahapDomain::AkanMasuk => Self::AkanMasuk,
            TahapDomain::Aktif => Self::Aktif,
            TahapDomain::AkanKeluar => Self::AkanKeluar,
            TahapDomain::Selesai => Self::Selesai,
            TahapDomain::Batal => Self::Batal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kondisi {
    Baik,
    Rusak,
    Hilang,
}

impl Kondisi {
    fn teks(self) -> &'static str {
        match self {
            Self::Baik => "baik",
            Self::Rusak => "rusak",
            Self::Hilang => "hilang",
        }
    }

    fn dari_teks(teks: &str) -> Self {
        match teks {
            "rusak" => Self::Rusak,
            "hilang" => Self::Hilang,
            _ => Self::Baik,
        }
    }
}

// ── Pemeriksaan isian ───────────────────────────────────────────────────────

fn nomor_hp_sah(kolom: &'static str, teks: &str) -> Result<String, Galat> {
    match Identitas::baca(teks) {
        Some(Identitas::NomorHp(n)) => Ok(n),
        _ => Err(Galat::Isian(
            kolom,
            "Isi nomor HP yang benar. Contoh: 0812 3456 7890.",
        )),
    }
}

fn periode_sah(bulan: i16) -> Result<i16, Galat> {
    if PERIODE.contains(&bulan) {
        Ok(bulan)
    } else {
        Err(Galat::Isian(
            "periode_bulan",
            "Pilih periode bayar 1, 3, 6, atau 12 bulan.",
        ))
    }
}

/// Akhir masa sewa harus setelah awalnya, dan salah ketik tahun ditolak.
fn sampai_sah(sampai: Option<Date>, mulai: Date) -> Result<Option<Date>, Galat> {
    match sampai {
        Some(s) if s <= mulai => Err(Galat::Isian(
            "sampai",
            "Tanggal akhir harus setelah tanggal mulai.",
        )),
        Some(s) if s > mulai.saturating_add(10.years()) => {
            Err(Galat::Isian("sampai", "Periksa lagi tahunnya."))
        }
        _ => Ok(sampai),
    }
}

/// Galat bila tanggal di luar rentang, dengan batasnya disebutkan.
pub fn dalam_rentang(kolom: &'static str, t: Date, dari: Date, ke: Date) -> Result<Date, Galat> {
    if (dari..=ke).contains(&t) {
        return Ok(t);
    }
    let tulis = |d: Date| format!("{}/{}/{}", d.day(), d.month(), d.year());
    Err(Galat::IsianRinci(
        kolom,
        if dari == ke {
            format!("Tanggalnya harus {}.", tulis(dari))
        } else {
            format!("Isi tanggal {} sampai {}.", tulis(dari), tulis(ke))
        },
    ))
}

fn terisi(e: sqlx::Error) -> Galat {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => TERISI,
        _ => e.into(),
    }
}

#[derive(Deserialize, ToSchema)]
pub struct IsianWali {
    pub nama: String,
    pub nomor_hp: String,
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPenghuni {
    pub nama: String,
    pub nomor_hp: String,
    /// Wajib untuk penghuni di bawah 18 tahun.
    #[schema(required = true)]
    pub wali: Option<IsianWali>,
}

impl IsianPenghuni {
    pub fn periksa(self) -> Result<IsiPenghuni, Galat> {
        Ok(IsiPenghuni {
            nama: nama_sah("nama", &self.nama)?,
            nomor_hp: nomor_hp_sah("nomor_hp", &self.nomor_hp)?,
            wali: self
                .wali
                .map(|w| {
                    Ok::<_, Galat>((
                        nama_sah("wali_nama", &w.nama)?,
                        nomor_hp_sah("wali_nomor_hp", &w.nomor_hp)?,
                    ))
                })
                .transpose()?,
        })
    }
}

// ── Membaca ─────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct RingkasKontrak {
    pub id: Uuid,
    pub penghuni: Uuid,
    pub nama: String,
    pub properti: Uuid,
    pub kamar: Uuid,
    pub nomor: String,
    pub tahap: Tahap,
    #[schema(value_type = String, format = Date)]
    pub mulai: Date,
    /// Kosong bila tanpa batas waktu.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub sampai: Option<Date>,
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub rencana_keluar: Option<Date>,
    #[schema(required = true, value_type = Option<String>, format = Date)]
    pub berakhir: Option<Date>,
    /// Rupiah per bulan. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga: Option<i64>,
    /// Sisa hari sampai masa sewa habis, negatif bila sudah lewat. Hanya untuk kontrak yang berjalan.
    #[schema(required = true)]
    pub sisa_hari: Option<i32>,
}

/// Penghuni selalu boleh melihat nominal kontraknya sendiri.
pub fn lihat_nominal(saya: &Anggota) -> bool {
    saya.lihat_nominal || saya.peran == Peran::Penghuni
}

fn ringkas(
    k: &KontrakDb,
    ketentuan: &[KetentuanDb],
    hari_ini: Date,
    nominal: bool,
) -> RingkasKontrak {
    let tahap = tahap(k.status.0, k.mulai, k.rencana_keluar, hari_ini).into();
    let berjalan = matches!(tahap, Tahap::Aktif | Tahap::AkanKeluar);
    RingkasKontrak {
        id: k.id,
        penghuni: k.penghuni_id,
        nama: k.nama.clone(),
        properti: k.properti_id,
        kamar: k.kamar_id,
        nomor: k.nomor.clone(),
        tahap,
        mulai: k.mulai,
        sampai: k.sampai,
        rencana_keluar: k.rencana_keluar,
        berakhir: k.berakhir,
        harga: sekarang(ketentuan, k.berakhir.unwrap_or(hari_ini))
            .map(|t| t.harga)
            .filter(|_| nominal),
        sisa_hari: k
            .sampai
            .filter(|_| berjalan)
            .map(|s| (s - hari_ini).get_days()),
    }
}

fn sekarang(ketentuan: &[KetentuanDb], tanggal: Date) -> Option<&KetentuanDb> {
    let berlaku: Vec<Date> = ketentuan.iter().map(|t| t.berlaku).collect();
    ketentuan_pada(&berlaku, tanggal).and_then(|i| ketentuan.get(i))
}

/// Owner melihat semuanya, penjaga properti tugasnya, penghuni kontraknya sendiri.
#[utoipa::path(get, path = "/organisasi/{organisasi}/kontrak", operation_id = "daftarKontrak",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = [RingkasKontrak]),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn daftar(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<Json<Vec<RingkasKontrak>>, Galat> {
    let mut ruang = saya.ruang(&app).await?;
    let kontrak = ruang.daftar_kontrak(saya.lingkup()).await?;
    let ketentuan = ruang.semua_ketentuan().await?;
    let zona = ruang.semua_zona().await?;
    let kini = Timestamp::now();
    Ok(Json(
        kontrak
            .iter()
            .filter_map(|k| {
                let hari_ini = zona.get(&k.properti_id)?.0.tanggal(kini);
                let ketentuan = ketentuan.get(&k.id).map_or(&[][..], Vec::as_slice);
                Some(ringkas(k, ketentuan, hari_ini, lihat_nominal(&saya)))
            })
            .collect(),
    ))
}

#[derive(Serialize, ToSchema)]
pub struct Wali {
    pub nama: String,
    pub nomor_hp: String,
}

#[derive(Serialize, ToSchema)]
pub struct Penghuni {
    pub id: Uuid,
    pub nama: String,
    /// Kosong bila data pribadinya sudah dihapus.
    #[schema(required = true)]
    pub nomor_hp: Option<String>,
    /// Terisi untuk penghuni di bawah 18 tahun.
    #[schema(required = true)]
    pub wali: Option<Wali>,
    #[schema(value_type = String, format = DateTime)]
    pub persetujuan_pada: Timestamp,
    pub punya_akun: bool,
    /// Ia menghapus akunnya dan meminta datanya di kos ini ikut dihapus.
    pub minta_hapus: bool,
}

/// Berlaku sampai ketentuan berikutnya.
#[derive(Serialize, ToSchema)]
pub struct Ketentuan {
    #[schema(value_type = String, format = Date)]
    pub berlaku: Date,
    pub nomor: String,
    /// Rupiah per bulan. Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub harga: Option<i64>,
    pub periode_bulan: i16,
    /// Yang berlaku sekarang, atau yang terakhir berlaku bila kontraknya selesai.
    pub sekarang: bool,
}

#[derive(Serialize, ToSchema)]
pub struct BarangDiperiksa {
    pub jenis: Jenis,
    pub kondisi: Kondisi,
    pub biaya: i64,
}

#[derive(Serialize, ToSchema)]
pub struct Potongan {
    pub keterangan: String,
    pub jumlah: i64,
}

/// Hasil pemeriksaan saat keluar dan hitungan uang jaminannya.
#[derive(Serialize, ToSchema)]
pub struct HasilKeluar {
    pub barang: Vec<BarangDiperiksa>,
    pub potongan: Vec<Potongan>,
    pub jumlah_potongan: i64,
    /// Jaminan yang dipakai membayar tagihan yang belum lunas.
    pub untuk_tagihan: i64,
    pub dikembalikan: i64,
    /// Yang masih harus dibayar penghuni karena jaminannya tidak cukup.
    pub kurang: i64,
}

#[derive(Serialize, ToSchema)]
pub struct RincianKontrak {
    #[serde(flatten)]
    pub ringkas: RingkasKontrak,
    pub data_penghuni: Penghuni,
    pub nama_properti: String,
    pub tanggal_tagih: i16,
    /// Kosong bila Anda tidak boleh melihat nominal.
    #[schema(required = true)]
    pub jaminan: Option<i64>,
    /// Dari yang terlama.
    pub ketentuan: Vec<Ketentuan>,
    #[schema(required = true)]
    pub alasan_batal: Option<String>,
    pub dibuat_oleh: String,
    /// Anda sendiri yang mengusulkannya.
    pub buatan_saya: bool,
    /// Terisi setelah penghuni keluar, bila Anda boleh melihat nominal.
    #[schema(required = true)]
    pub keluar: Option<HasilKeluar>,
    /// Tanggal hari ini di lokasi kos.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/kontrak/{kontrak}", operation_id = "bukaKontrak",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), responses(
    (status = 200, body = RincianKontrak),
    (status = 401, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<RincianKontrak>, Galat> {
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
    let p = ruang
        .satu_penghuni(k.penghuni_id, Lingkup::Semua)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let ketentuan = ruang.ketentuan(id).await?;
    let nominal = lihat_nominal(&saya);
    let keluar = if k.status.0 == Status::Selesai && nominal {
        let barang = ruang.pemeriksaan(id).await?;
        let potongan = ruang.potongan(id).await?;
        let semua = barang
            .iter()
            .map(|b| b.biaya)
            .chain(potongan.iter().map(|p| p.1));
        let h = hitung_jaminan(k.jaminan, semua);
        let untuk_tagihan = ruang.dari_jaminan(id).await?;
        Some(HasilKeluar {
            barang: barang
                .into_iter()
                .map(|b| BarangDiperiksa {
                    jenis: b.jenis.0.into(),
                    kondisi: Kondisi::dari_teks(&b.kondisi),
                    biaya: b.biaya,
                })
                .collect(),
            potongan: potongan
                .into_iter()
                .map(|(keterangan, jumlah)| Potongan { keterangan, jumlah })
                .collect(),
            jumlah_potongan: h.potongan,
            untuk_tagihan,
            dikembalikan: h.dikembalikan - untuk_tagihan,
            kurang: h.kurang,
        })
    } else {
        None
    };
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let kini = sekarang(&ketentuan, k.berakhir.unwrap_or(hari_ini)).map(|t| t.berlaku);
    Ok(Json(RincianKontrak {
        ringkas: ringkas(&k, &ketentuan, hari_ini, nominal),
        data_penghuni: Penghuni {
            id: p.id,
            nama: p.nama,
            nomor_hp: p.nomor_hp,
            wali: p
                .wali_nama
                .zip(p.wali_nomor_hp)
                .map(|(nama, nomor_hp)| Wali { nama, nomor_hp }),
            persetujuan_pada: p.persetujuan_pada,
            punya_akun: p.punya_akun,
            minta_hapus: p.minta_hapus,
        },
        nama_properti: b.nama,
        tanggal_tagih: k.tanggal_tagih,
        jaminan: nominal.then_some(k.jaminan),
        ketentuan: ketentuan
            .into_iter()
            .map(|t| Ketentuan {
                sekarang: Some(t.berlaku) == kini,
                berlaku: t.berlaku,
                nomor: t.nomor,
                harga: nominal.then_some(t.harga),
                periode_bulan: t.periode_bulan,
            })
            .collect(),
        alasan_batal: k.alasan_batal,
        dibuat_oleh: k.pembuat,
        buatan_saya: k.dibuat_oleh == saya.pengguna.id,
        keluar,
        hari_ini,
    }))
}

// ── Masuk ───────────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianKontrak {
    kamar: Uuid,
    /// Penghuni yang datanya sudah ada, misalnya yang pernah tinggal. Kosong berarti orang baru.
    #[schema(required = true)]
    penghuni: Option<Uuid>,
    /// Wajib untuk orang baru.
    #[schema(required = true)]
    data_penghuni: Option<IsianPenghuni>,
    /// Penghuni, atau walinya, sudah menyetujui pemberitahuan data pribadi.
    setuju_data: bool,
    #[schema(value_type = String, format = Date)]
    mulai: Date,
    /// Kosong berarti tanpa batas waktu.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    sampai: Option<Date>,
    periode_bulan: i16,
    /// Tanggal jatuh tempo setiap periode. Kosong berarti sama dengan tanggal mulai.
    #[schema(required = true)]
    tanggal_tagih: Option<i16>,
    /// Periode sebelum tanggal ini dianggap sudah dibayar. Kosong berarti
    /// penagihan dimulai dari periode yang sedang berjalan.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    tagih_sejak: Option<Date>,
    /// Rupiah per bulan. Kosong berarti harga kamar saat ini.
    #[schema(required = true)]
    harga: Option<i64>,
    /// Uang jaminan yang diterima. Kosong berarti tidak ada.
    #[schema(required = true)]
    jaminan: Option<i64>,
}

/// Kontrak baru sebelum diperiksa. Dipakai formulir dan impor, supaya aturannya sama.
pub struct RencanaKontrak {
    pub mulai: Date,
    pub sampai: Option<Date>,
    pub periode_bulan: i16,
    pub tanggal_tagih: Option<i16>,
    pub tagih_sejak: Option<Date>,
    pub harga: i64,
    pub jaminan: i64,
}

impl RencanaKontrak {
    pub fn periksa(self, kamar: Uuid, hari_ini: Date) -> Result<IsiKontrak, Galat> {
        let mulai = self.mulai;
        if mulai < TANGGAL_TERTUA || mulai > hari_ini.saturating_add(1.year()) {
            return Err(Galat::Isian("mulai", "Periksa lagi tahunnya."));
        }
        let tanggal_tagih = self.tanggal_tagih.unwrap_or_else(|| mulai.day().into());
        if !(1..=31).contains(&tanggal_tagih) {
            return Err(Galat::Isian("tanggal_tagih", "Isi tanggal 1 sampai 31."));
        }
        let periode_bulan = periode_sah(self.periode_bulan)?;
        let jadwal = Jadwal {
            mulai,
            tanggal_tagih,
            sampai: None,
            keluar: None,
            ketentuan: vec![KetentuanTagihan {
                berlaku: mulai,
                harga: 0,
                periode_bulan,
            }],
        };
        let tagih_sejak = match self.tagih_sejak {
            // Dua tahun cukup untuk mencatat tunggakan lama tanpa ratusan tagihan.
            Some(t) => jadwal.awal_sejak(dalam_rentang(
                "tagih_sejak",
                t,
                mulai.max(hari_ini.saturating_sub(2.years())),
                mulai.max(hari_ini).saturating_add(1.year()),
            )?),
            None => jadwal.awal_berjalan(hari_ini),
        };
        Ok(IsiKontrak {
            kamar,
            mulai,
            sampai: sampai_sah(self.sampai, mulai)?,
            tanggal_tagih,
            tagih_sejak,
            periode_bulan,
            harga: harga_sah("harga", self.harga)?,
            jaminan: harga_sah("jaminan", self.jaminan)?,
        })
    }
}

pub fn sebutan(nomor: &str, b: &Bangunan) -> String {
    format!("kamar {nomor} di {}", b.nama)
}

/// Harga kamar yang berlaku saat ini.
async fn harga_kamar(ruang: &mut Ruang, k: &KamarDb) -> Result<i64, Galat> {
    let tipe = ruang
        .satu_tipe(k.tipe_id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    Ok(k.harga_khusus.unwrap_or(tipe.harga))
}

/// Kontrak dari owner langsung berlaku. Dari penjaga menjadi usulan.
///
/// Penjaga yang tidak boleh melihat nominal tidak bisa menentukannya. Usulannya
/// memakai harga kamar, dan owner bisa mengubahnya saat menyetujui.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak", operation_id = "buatKontrak",
    params(("organisasi" = Uuid, Path)), request_body = IsianKontrak, responses(
    (status = 201, body = Dibuat),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buat(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Isi(isian): Isi<IsianKontrak>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .satu_kamar(isian.kamar, saya.batas_properti())
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let (kamar, b) = kunci_kamar(&mut ruang, isian.kamar).await?;
    if let Some(id) = isian.penghuni {
        ruang
            .satu_penghuni(id, saya.lingkup())
            .await?
            .filter(|p| p.nomor_hp.is_some())
            .ok_or(Galat::TidakDitemukan)?;
    }
    if kamar.diarsipkan {
        return Err(DI_ARSIP);
    }

    let data = match (isian.penghuni, isian.data_penghuni) {
        (Some(_), _) => None,
        (None, Some(data)) => Some(data.periksa()?),
        (None, None) => return Err(Galat::Isian("nama", "Isi data penghuninya.")),
    };
    if data.is_some() && !isian.setuju_data {
        return Err(Galat::Isian(
            "setuju_data",
            "Data hanya boleh disimpan setelah penghuni atau walinya setuju.",
        ));
    }
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let harga_kini = harga_kamar(&mut ruang, &kamar).await?;
    let isi = RencanaKontrak {
        mulai: isian.mulai,
        sampai: isian.sampai,
        periode_bulan: isian.periode_bulan,
        tanggal_tagih: isian.tanggal_tagih,
        tagih_sejak: isian.tagih_sejak,
        harga: isian
            .harga
            .filter(|_| saya.lihat_nominal)
            .unwrap_or(harga_kini),
        jaminan: isian.jaminan.filter(|_| saya.lihat_nominal).unwrap_or(0),
    }
    .periksa(kamar.id, hari_ini)?;

    let status = if saya.peran == Peran::Owner {
        Status::Aktif
    } else {
        Status::Usulan
    };
    if status == Status::Aktif && ada_penghuni(&mut ruang, &kamar).await? {
        return Err(TERISI);
    }
    let penghuni = match (isian.penghuni, data) {
        (Some(id), _) => id,
        (None, Some(data)) => ruang.buat_penghuni(&data, VERSI_PERSETUJUAN).await?,
        (None, None) => return Err(Galat::TidakDitemukan),
    };
    let id = ruang
        .buat_kontrak(penghuni, &isi, status)
        .await
        .map_err(terisi)?;
    ruang.terbitkan(id, hari_ini).await?;
    let aksi = if status == Status::Aktif {
        "kontrak_dibuat"
    } else {
        "kontrak_diusulkan"
    };
    ruang.catat(aksi, &sebutan(&kamar.nomor, &b)).await?;
    ruang.simpan().await?;
    Ok((StatusCode::CREATED, Json(Dibuat { id })))
}

async fn ada_penghuni(ruang: &mut Ruang, kamar: &KamarDb) -> Result<bool, Galat> {
    let hunian = ruang.hunian(kamar.properti_id).await?;
    Ok(hunian.iter().any(|h| h.kamar_id == kamar.id))
}

/// Kontrak dalam keadaan terkunci, beserta propertinya dan hari ini di sana.
pub async fn kunci_kontrak(
    ruang: &mut Ruang,
    id: Uuid,
    lingkup: Lingkup,
) -> Result<(KontrakDb, Bangunan, Date), Galat> {
    let k = ruang
        .satu_kontrak(id, lingkup)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let b = ruang
        .kunci_bangunan(k.properti_id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    // Dibaca ulang, karena bisa berubah selama menunggu kunci.
    let k = ruang
        .satu_kontrak(id, lingkup)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    Ok((k, b, hari_ini))
}

/// Seperti `kunci_kontrak`, ditambah ketentuan yang sedang berlaku.
async fn kunci_berjalan(
    ruang: &mut Ruang,
    id: Uuid,
) -> Result<(KontrakDb, Bangunan, Date, KetentuanDb), Galat> {
    let (k, b, hari_ini) = kunci_kontrak(ruang, id, Lingkup::Semua).await?;
    if k.status.0 != Status::Aktif {
        return Err(BUKAN_AKTIF);
    }
    let ketentuan = ruang.ketentuan(id).await?;
    let t = sekarang(&ketentuan, hari_ini)
        .cloned()
        .ok_or(Galat::TidakDitemukan)?;
    Ok((k, b, hari_ini, t))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianSetuju {
    /// Rupiah per bulan.
    harga: i64,
    jaminan: i64,
}

#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/setujui", operation_id = "setujuiKontrak",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianSetuju, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn setujui(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianSetuju>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini) = kunci_kontrak(&mut ruang, id, Lingkup::Semua).await?;
    if k.status.0 != Status::Usulan {
        return Err(Galat::Bentrok(
            "Usulan ini sudah diputuskan. Muat ulang halaman.",
        ));
    }
    let harga = harga_sah("harga", isian.harga)?;
    let jaminan = harga_sah("jaminan", isian.jaminan)?;
    ruang.setujui_kontrak(id, jaminan).await.map_err(terisi)?;
    let periode = ruang
        .ketentuan(id)
        .await?
        .first()
        .map_or(1, |t| t.periode_bulan);
    ruang
        .ganti_ketentuan(id, k.mulai, k.kamar_id, harga, periode)
        .await?;
    ruang.terbitkan(id, hari_ini).await?;
    ruang
        .catat("kontrak_disetujui", &sebutan(&k.nomor, &b))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBatal {
    alasan: String,
}

/// Tolak usulan, tarik usulan sendiri, atau batalkan penghuni yang belum masuk.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/batalkan", operation_id = "batalkanKontrak",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianBatal, responses(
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
    Isi(isian): Isi<IsianBatal>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini) = kunci_kontrak(&mut ruang, id, saya.lingkup()).await?;
    let usulan = k.status.0 == Status::Usulan;
    if saya.peran != Peran::Owner && !(usulan && k.dibuat_oleh == saya.pengguna.id) {
        return Err(Galat::TidakDiizinkan);
    }
    if !usulan && (k.status.0 != Status::Aktif || k.mulai <= hari_ini) {
        return Err(Galat::Bentrok(
            "Kontrak yang sudah berjalan diakhiri lewat proses keluar.",
        ));
    }
    let alasan = keterangan_sah("alasan", &isian.alasan, 200)?;
    ruang.batalkan_kontrak(id, &alasan).await?;
    ruang
        .tutup_tagihan(id, hari_ini, None, "Kontraknya dibatalkan")
        .await?;
    ruang
        .catat("kontrak_dibatalkan", &sebutan(&k.nomor, &b))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn keterangan_sah(kolom: &'static str, teks: &str, batas: usize) -> Result<String, Galat> {
    let rapi = teks.split_whitespace().collect::<Vec<_>>().join(" ");
    if (1..=batas).contains(&rapi.chars().count()) && !rapi.chars().any(char::is_control) {
        Ok(rapi)
    } else {
        Err(Galat::IsianRinci(
            kolom,
            format!("Isi keterangan, paling banyak {batas} huruf."),
        ))
    }
}

// ── Selama tinggal ──────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianPerpanjang {
    /// Kosong berarti tanpa batas waktu.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    sampai: Option<Date>,
    /// Harga dan periode baru berlaku mulai tanggal ini.
    #[schema(value_type = String, format = Date)]
    berlaku: Date,
    /// Rupiah per bulan.
    harga: i64,
    periode_bulan: i16,
}

/// Ubah akhir masa sewa, dan bila perlu harga serta periodenya.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/perpanjang", operation_id = "perpanjangKontrak",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianPerpanjang, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn perpanjang(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianPerpanjang>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini, t) = kunci_berjalan(&mut ruang, id).await?;
    let paling_jauh = k
        .sampai
        .unwrap_or(hari_ini)
        .max(hari_ini)
        .max(t.berlaku)
        .saturating_add(1.year());
    let berlaku = dalam_rentang("berlaku", isian.berlaku, t.berlaku, paling_jauh)?;
    let sampai = sampai_sah(isian.sampai, berlaku)?;
    let harga = harga_sah("harga", isian.harga)?;
    let periode = periode_sah(isian.periode_bulan)?;
    let tetap = (harga, periode) == (t.harga, t.periode_bulan);
    if tetap {
        // Ketentuannya sama, jadi cukup membuang perubahan yang tadinya dijadwalkan.
        ruang
            .ganti_ketentuan(id, t.berlaku, t.kamar_id, harga, periode)
            .await?;
    } else {
        ruang
            .ganti_ketentuan(id, berlaku, k.kamar_id, harga, periode)
            .await?;
    }
    ruang.atur_masa_kontrak(id, sampai).await?;
    // Tagihan terakhir bisa terpotong oleh akhir masa sewa yang lama atau yang baru.
    let batas = [k.sampai, sampai].into_iter().flatten().min();
    ruang
        .susun_ulang(id, hari_ini, |t| {
            t.dari > hari_ini
                || (!tetap && t.dari >= berlaku)
                || batas.is_some_and(|b| t.sampai.is_some_and(|s| s >= b))
        })
        .await?;
    ruang
        .catat("kontrak_diperpanjang", &sebutan(&k.nomor, &b))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPindah {
    kamar: Uuid,
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    /// Rupiah per bulan di kamar baru. Menggantikan perubahan harga yang sudah dijadwalkan.
    harga: i64,
}

/// Pindah ke kamar lain di properti yang sama. Kontrak dan jaminannya tetap.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/pindah", operation_id = "pindahKamar",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianPindah, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn pindah(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianPindah>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini, t) = kunci_berjalan(&mut ruang, id).await?;
    let baru = ruang
        .satu_kamar(isian.kamar, None)
        .await?
        .filter(|m| m.properti_id == k.properti_id)
        .ok_or(Galat::TidakDitemukan)?;
    if baru.diarsipkan {
        return Err(DI_ARSIP);
    }
    if baru.id == k.kamar_id {
        return Err(Galat::Isian(
            "kamar",
            "Penghuni sudah tinggal di kamar ini.",
        ));
    }
    let tanggal = dalam_rentang("tanggal", isian.tanggal, t.berlaku, hari_ini.max(t.berlaku))?;
    let harga = harga_sah("harga", isian.harga)?;
    if ada_penghuni(&mut ruang, &baru).await? {
        return Err(TERISI);
    }
    ruang.pindahkan_kontrak(id, baru.id).await.map_err(terisi)?;
    ruang
        .ganti_ketentuan(id, tanggal, baru.id, harga, t.periode_bulan)
        .await?;
    ruang
        .susun_ulang(id, hari_ini, |t| t.dari >= tanggal)
        .await?;
    ruang
        .catat(
            "kontrak_dipindah",
            &format!("kamar {} ke {} di {}", k.nomor, baru.nomor, b.nama),
        )
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianJaminan {
    jaminan: i64,
}

/// Betulkan jumlah uang jaminan yang sudah diterima.
#[utoipa::path(put, path = "/organisasi/{organisasi}/kontrak/{kontrak}/jaminan", operation_id = "aturJaminan",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianJaminan, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_jaminan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianJaminan>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, _, _) = kunci_berjalan(&mut ruang, id).await?;
    let jaminan = harga_sah("jaminan", isian.jaminan)?;
    ruang.atur_jaminan(id, jaminan).await?;
    ruang
        .catat("jaminan_diatur", &sebutan(&k.nomor, &b))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Keluar ──────────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct IsianRencana {
    /// Kosong berarti tidak jadi keluar.
    #[schema(required = true, value_type = Option<String>, format = Date)]
    tanggal: Option<Date>,
}

/// Catat atau hapus rencana keluar. Kontraknya tetap berjalan sampai diakhiri.
#[utoipa::path(put, path = "/organisasi/{organisasi}/kontrak/{kontrak}/rencana-keluar", operation_id = "rencanaKeluar",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianRencana, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn rencana_keluar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianRencana>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini, _) = kunci_berjalan(&mut ruang, id).await?;
    let awal = hari_ini.max(k.mulai);
    let tanggal = isian
        .tanggal
        .map(|t| dalam_rentang("tanggal", t, awal, awal.saturating_add(2.years())))
        .transpose()?;
    ruang.rencanakan_keluar(id, tanggal).await?;
    ruang
        .susun_ulang(id, hari_ini, |t| t.dari > hari_ini)
        .await?;
    let aksi = if tanggal.is_some() {
        "rencana_keluar_dicatat"
    } else {
        "rencana_keluar_dihapus"
    };
    ruang.catat(aksi, &sebutan(&k.nomor, &b)).await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPemeriksaan {
    barang: Uuid,
    kondisi: Kondisi,
    /// Rupiah yang dipotong dari jaminan. Nol bila kondisinya baik.
    biaya: i64,
}

#[derive(Deserialize, ToSchema)]
pub struct IsianPotongan {
    keterangan: String,
    jumlah: i64,
}

#[derive(Deserialize, ToSchema)]
pub struct IsianAkhiri {
    /// Hari terakhir tinggal.
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    /// Semua barang yang masih terpasang di kamarnya, masing-masing satu kali.
    pemeriksaan: Vec<IsianPemeriksaan>,
    /// Potongan lain di luar tagihan, misalnya kunci yang hilang.
    potongan: Vec<IsianPotongan>,
    /// Pakai sisa jaminan untuk membayar tagihan yang belum lunas.
    #[serde(default)]
    potong_tunggakan: bool,
}

/// Akhiri kontrak dengan pemeriksaan barang dan hitungan uang jaminan.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/akhiri", operation_id = "akhiriKontrak",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianAkhiri, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn akhiri(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianAkhiri>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini, t) = kunci_berjalan(&mut ruang, id).await?;
    if k.mulai > hari_ini {
        return Err(Galat::Bentrok(
            "Penghuni belum masuk. Batalkan kontraknya, bukan mengakhirinya.",
        ));
    }
    let tanggal = dalam_rentang("tanggal", isian.tanggal, t.berlaku, hari_ini)?;
    let mut terpasang: Vec<Uuid> = ruang
        .barang(k.kamar_id)
        .await?
        .iter()
        .filter(|b| b.dilepas.is_none())
        .map(|b| b.id)
        .collect();
    let mut diperiksa: Vec<Uuid> = isian.pemeriksaan.iter().map(|p| p.barang).collect();
    terpasang.sort_unstable();
    diperiksa.sort_unstable();
    if terpasang != diperiksa {
        return Err(Galat::Bentrok(
            "Daftar barang di kamar ini berubah. Muat ulang halaman, lalu periksa lagi.",
        ));
    }
    let barang = isian
        .pemeriksaan
        .iter()
        .map(|p| {
            let biaya = harga_sah("biaya", p.biaya)?;
            if p.kondisi == Kondisi::Baik && biaya != 0 {
                return Err(Galat::Isian("biaya", "Barang yang baik tidak dipotong."));
            }
            Ok((p.barang, p.kondisi.teks(), biaya))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if isian.potongan.len() > 20 {
        return Err(Galat::Isian("potongan", "Paling banyak 20 potongan."));
    }
    let potongan = isian
        .potongan
        .iter()
        .map(|p| {
            let keterangan = keterangan_sah("potongan", &p.keterangan, 100)?;
            let jumlah = harga_sah("potongan", p.jumlah)?;
            if jumlah == 0 {
                return Err(Galat::Isian("potongan", "Isi jumlah potongannya."));
            }
            Ok((keterangan, jumlah))
        })
        .collect::<Result<Vec<_>, _>>()?;
    ruang.terbitkan(id, hari_ini).await?;
    ruang
        .akhiri_kontrak(id, tanggal, &barang, &potongan)
        .await?;
    ruang
        .tutup_tagihan(id, hari_ini, Some(tanggal), "Penghuni sudah keluar")
        .await?;
    let semua = barang.iter().map(|b| b.2);
    let h = hitung_jaminan(k.jaminan, semua.chain(potongan.iter().map(|p| p.1)));
    if h.kurang > 0 {
        ruang.tagih_kekurangan(id, tanggal, h.kurang).await?;
    }
    if isian.potong_tunggakan && h.dikembalikan > 0 {
        let (tagihan, bayar) = ruang.buku(id).await?;
        let isi: Vec<_> = tagihan.iter().map(Tagihan::hitungan).collect();
        let hasil = hitung(&isi, &bayar, tanggal);
        let sisa: i64 = hasil.posisi.iter().zip(&isi).map(|(p, t)| p.sisa(t)).sum();
        let jumlah = sisa.min(h.dikembalikan);
        if jumlah > 0 {
            let isi = IsiPembayaran {
                kunci: Uuid::new_v4(),
                jumlah,
                tanggal,
                metode: Metode::Jaminan,
                berkas: None,
            };
            ruang.catat_pembayaran(id, isi, true).await?;
        }
    }
    ruang
        .catat("kontrak_selesai", &sebutan(&k.nomor, &b))
        .await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Data penghuni ───────────────────────────────────────────────────────────

#[utoipa::path(put, path = "/organisasi/{organisasi}/penghuni/{penghuni}", operation_id = "aturPenghuni",
    params(("organisasi" = Uuid, Path), ("penghuni" = Uuid, Path)), request_body = IsianPenghuni, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn atur_penghuni(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianPenghuni>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .satu_penghuni(id, Lingkup::Semua)
        .await?
        // Yang datanya sudah dihapus tidak bisa diisi lagi.
        .filter(|p| p.nomor_hp.is_some())
        .ok_or(Galat::TidakDitemukan)?;
    let isi = isian.periksa()?;
    ruang.atur_penghuni(id, &isi).await?;
    // Riwayat tidak bisa dihapus, jadi nama penghuni tidak ditulis di sana.
    ruang.catat("penghuni_diatur", "").await?;
    ruang.simpan().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Undangan supaya penghuni bisa melihat kamarnya sendiri. Akunnya langsung tersambung.
#[utoipa::path(post, path = "/organisasi/{organisasi}/penghuni/{penghuni}/undangan", operation_id = "undangPenghuni",
    params(("organisasi" = Uuid, Path), ("penghuni" = Uuid, Path)), responses(
    (status = 201, body = UndanganBaru),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
))]
pub async fn undang(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<(StatusCode, Json<UndanganBaru>), Galat> {
    let (_, id) = jalur;
    saya.wajib(PENGELOLA)?;
    let mut ruang = saya.ruang(&app).await?;
    let p = ruang
        .satu_penghuni(id, saya.lingkup())
        .await?
        .filter(|p| p.nomor_hp.is_some())
        .ok_or(Galat::TidakDitemukan)?;
    if p.punya_akun {
        return Err(Galat::Bentrok("Penghuni ini sudah punya akun."));
    }
    let (token, hash) = rahasia::token().map_err(Galat::KataSandi)?;
    let (id, kedaluwarsa) = ruang
        .buat_undangan(PeranDb(Peran::Penghuni), &[], Some(id), &hash)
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
