//! Impor kamar dan penghuni dari CSV atau Excel.
//!
//! Pratinjau dan penyimpanan memakai pemeriksaan yang sama. File disimpan
//! seluruhnya dalam satu transaksi, atau tidak sama sekali.

use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    body::Bytes,
    extract::{
        Query, State,
        rejection::{BytesRejection, QueryRejection},
    },
};
use jiff::{Timestamp, civil::Date};
use kos_db::{
    kontrak::{IsiKontrak, IsiPenghuni},
    kos::{Kamar, TipeKamar},
    ruang::Ruang,
};
use kos_domain::{
    impor::{Sel, baca_bulat, baca_hp, baca_periode, baca_rupiah, baca_tanggal},
    kontrak::{Status, VERSI_PERSETUJUAN},
    kos::KAMAR_PER_PROPERTI,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    berkas::IsiBerkas,
    galat::IsiGalat,
    kontrak::{IsianPenghuni, IsianWali, RencanaKontrak},
    kos::{aktif, harga_sah, lantai_ada, nomor_sah, periksa_batas_kamar},
    masuk::{Anggota, Jalur},
    organisasi::OWNER,
    tabel::{self, Tabel},
};

pub const BATAS_FILE: usize = 1024 * 1024;

const TIDAK_TERBACA: &str = "Tidak bisa dibaca.";

// ── Kolom ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kolom {
    Nomor,
    Lantai,
    Tipe,
    HargaKamar,
    Nama,
    NomorHp,
    WaliNama,
    WaliNomorHp,
    Mulai,
    Sampai,
    Periode,
    TanggalTagih,
    TagihSejak,
    HargaSewa,
    Jaminan,
}

impl Kolom {
    const SEMUA: [Self; 15] = [
        Self::Nomor,
        Self::Lantai,
        Self::Tipe,
        Self::HargaKamar,
        Self::Nama,
        Self::NomorHp,
        Self::WaliNama,
        Self::WaliNomorHp,
        Self::Mulai,
        Self::Sampai,
        Self::Periode,
        Self::TanggalTagih,
        Self::TagihSejak,
        Self::HargaSewa,
        Self::Jaminan,
    ];

    /// Kolom yang hanya berarti bila barisnya punya penghuni.
    const PENGHUNI: [Self; 10] = [
        Self::NomorHp,
        Self::WaliNama,
        Self::WaliNomorHp,
        Self::Mulai,
        Self::Sampai,
        Self::Periode,
        Self::TanggalTagih,
        Self::TagihSejak,
        Self::HargaSewa,
        Self::Jaminan,
    ];

    fn judul(self) -> &'static str {
        match self {
            Self::Nomor => "Nomor kamar",
            Self::Lantai => "Lantai",
            Self::Tipe => "Tipe kamar",
            Self::HargaKamar => "Harga kamar",
            Self::Nama => "Nama penghuni",
            Self::NomorHp => "Nomor HP",
            Self::WaliNama => "Nama wali",
            Self::WaliNomorHp => "Nomor HP wali",
            Self::Mulai => "Mulai tinggal",
            Self::Sampai => "Sampai",
            Self::Periode => "Periode bayar",
            Self::TanggalTagih => "Tanggal jatuh tempo",
            Self::TagihSejak => "Tagih sejak",
            Self::HargaSewa => "Harga sewa",
            Self::Jaminan => "Uang jaminan",
        }
    }

    /// Nama lain yang lazim di catatan orang, tanpa spasi dan tanda baca.
    fn sebutan_lain(self) -> &'static [&'static str] {
        match self {
            Self::Nomor => &["nokamar", "kamar"],
            Self::Tipe => &["tipe"],
            Self::Nama => &["nama", "penghuni"],
            Self::NomorHp => &["nohp", "hp", "telepon", "notelepon", "nomortelepon"],
            Self::WaliNomorHp => &["nohpwali", "hpwali"],
            Self::Mulai => &["mulai", "tanggalmasuk", "tanggalmulai"],
            Self::Periode => &["periodebayarbulan", "periode"],
            Self::TanggalTagih => &["jatuhtempo", "tanggaltagih"],
            Self::Jaminan => &["jaminan", "deposit"],
            _ => &[],
        }
    }

    fn cari(judul: &str) -> Option<Self> {
        let rapat = |t: &str| -> String {
            t.chars()
                .filter(|h| h.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect()
        };
        let judul = rapat(judul);
        Self::SEMUA
            .into_iter()
            .find(|k| rapat(k.judul()) == judul || k.sebutan_lain().contains(&judul.as_str()))
    }

    /// Kolom di file yang sesuai dengan isian formulir kontrak.
    fn dari_isian(isian: &str) -> Self {
        match isian {
            "nama" => Self::Nama,
            "nomor_hp" => Self::NomorHp,
            "wali_nama" => Self::WaliNama,
            "wali_nomor_hp" => Self::WaliNomorHp,
            "sampai" => Self::Sampai,
            "periode_bulan" => Self::Periode,
            "tanggal_tagih" => Self::TanggalTagih,
            "tagih_sejak" => Self::TagihSejak,
            "harga" => Self::HargaSewa,
            "jaminan" => Self::Jaminan,
            _ => Self::Mulai,
        }
    }
}

// ── Pemeriksaan ─────────────────────────────────────────────────────────────

/// Keadaan properti saat file diperiksa.
struct Keadaan {
    jumlah_lantai: i16,
    tipe: Vec<TipeKamar>,
    /// Tanpa yang diarsipkan.
    kamar: Vec<Kamar>,
    terisi: HashSet<Uuid>,
    hari_ini: Date,
}

struct KamarBaru {
    tipe: Uuid,
    lantai: i16,
    harga_khusus: Option<i64>,
}

enum Kamarnya {
    Ada(Uuid),
    Baru(KamarBaru),
}

struct Hasil {
    /// Kosong bila kamarnya salah.
    kamar: Option<Kamarnya>,
    /// Kamar di kontraknya baru diisi saat disimpan.
    penghuni: Option<(IsiPenghuni, IsiKontrak)>,
    tampil: BarisImpor,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GalatBaris {
    /// Judul kolomnya di file.
    pub kolom: String,
    pub pesan: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PenghuniImpor {
    pub nama: String,
    /// Orang dengan nama dan nomor HP yang sama sudah tercatat, jadi datanya dipakai lagi.
    pub sudah_tercatat: bool,
    #[schema(value_type = String, format = Date)]
    pub mulai: Date,
    /// Tagihan pertama yang akan dibuat. Sebelumnya dianggap sudah dibayar.
    #[schema(value_type = String, format = Date)]
    pub tagih_sejak: Date,
    pub harga: i64,
    pub periode_bulan: i16,
    pub jaminan: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BarisImpor {
    /// Nomor barisnya di file.
    pub baris: usize,
    pub nomor: String,
    /// Kamarnya belum ada dan akan dibuat.
    pub kamar_baru: bool,
    #[schema(required = true)]
    pub penghuni: Option<PenghuniImpor>,
    /// Kosong bila barisnya benar.
    pub galat: Vec<GalatBaris>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HasilImpor {
    /// Selalu salah untuk pratinjau, dan bila ada baris yang salah.
    pub tersimpan: bool,
    pub kamar_baru: usize,
    pub penghuni_baru: usize,
    pub baris_salah: usize,
    /// Judul kolom yang tidak dikenal. Isinya tidak dibaca dan tidak disimpan.
    pub kolom_dilewati: Vec<String>,
    pub baris: Vec<BarisImpor>,
}

/// Satu baris file dengan kesalahannya.
struct Baris<'a> {
    isi: HashMap<Kolom, &'a Sel>,
    galat: Vec<GalatBaris>,
}

impl Baris<'_> {
    fn salah(&mut self, kolom: Kolom, pesan: impl Into<String>) {
        self.galat.push(GalatBaris {
            kolom: kolom.judul().to_owned(),
            pesan: pesan.into(),
        });
    }

    /// Catat kesalahan dari pemeriksaan yang dipakai bersama formulir.
    fn terima<T>(
        &mut self,
        hasil: Result<T, Galat>,
        kolom: Option<Kolom>,
    ) -> Result<Option<T>, Galat> {
        match hasil {
            Ok(isi) => Ok(Some(isi)),
            Err(Galat::Isian(isian, pesan)) => {
                self.salah(kolom.unwrap_or_else(|| Kolom::dari_isian(isian)), pesan);
                Ok(None)
            }
            Err(Galat::IsianRinci(isian, pesan)) => {
                self.salah(kolom.unwrap_or_else(|| Kolom::dari_isian(isian)), pesan);
                Ok(None)
            }
            Err(lain) => Err(lain),
        }
    }

    fn teks(&self, kolom: Kolom) -> String {
        self.isi.get(&kolom).map(|s| s.teks()).unwrap_or_default()
    }

    /// Isi yang boleh kosong. Yang terisi tetapi tidak terbaca dicatat salah.
    fn baca<T>(&mut self, kolom: Kolom, baca: fn(&Sel) -> Option<T>, contoh: &str) -> Option<T> {
        let sel = *self.isi.get(&kolom)?;
        let hasil = baca(sel);
        if hasil.is_none() {
            self.salah(kolom, format!("{TIDAK_TERBACA} {contoh}"));
        }
        hasil
    }

    fn rupiah(&mut self, kolom: Kolom) -> Option<i64> {
        self.baca(kolom, baca_rupiah, "Tulis seperti 1500000 atau 1.500.000.")
    }

    fn tanggal(&mut self, kolom: Kolom) -> Option<Date> {
        self.baca(kolom, baca_tanggal, "Tulis seperti 31/01/2026.")
    }
}

/// Letak judul dan setiap kolomnya di file.
struct Judul {
    baris: usize,
    kolom: Vec<(usize, Kolom)>,
    dilewati: Vec<String>,
}

fn baca_judul(tabel: &Tabel) -> Result<Judul, Galat> {
    let (baris, isi) = tabel
        .iter()
        .enumerate()
        .find(|(_, b)| b.iter().any(|s| !s.kosong()))
        .ok_or(Galat::Isian("berkas", "File ini kosong."))?;
    let mut judul = Judul {
        baris,
        kolom: Vec::new(),
        dilewati: Vec::new(),
    };
    for (i, sel) in isi.iter().enumerate().filter(|(_, s)| !s.kosong()) {
        let teks = sel.teks();
        let Some(kolom) = Kolom::cari(&teks) else {
            judul.dilewati.push(teks.chars().take(60).collect());
            continue;
        };
        if judul.kolom.iter().any(|(_, k)| *k == kolom) {
            return Err(Galat::IsianRinci(
                "berkas",
                format!("Kolom \"{}\" ada dua kali.", kolom.judul()),
            ));
        }
        judul.kolom.push((i, kolom));
    }
    if !judul.kolom.iter().any(|(_, k)| *k == Kolom::Nomor) {
        return Err(Galat::Isian(
            "berkas",
            "Kolom \"Nomor kamar\" tidak ditemukan. Baris pertama harus berisi judul kolom, seperti di contoh.",
        ));
    }
    Ok(judul)
}

fn periksa_kamar(b: &mut Baris<'_>, k: &Keadaan) -> Result<Option<(Kamarnya, i64)>, Galat> {
    let nomor = nomor_sah("nomor", &b.teks(Kolom::Nomor));
    let Some(nomor) = b.terima(nomor, Some(Kolom::Nomor))? else {
        return Ok(None);
    };
    let lantai = b.baca(
        Kolom::Lantai,
        baca_bulat,
        "Tulis angkanya saja, misalnya 2.",
    );
    let harga = match b.rupiah(Kolom::HargaKamar) {
        Some(h) => b.terima(harga_sah("harga", h), Some(Kolom::HargaKamar))?,
        None => None,
    };
    let nama_tipe = b.teks(Kolom::Tipe);
    let tipe = if nama_tipe.is_empty() {
        None
    } else {
        let cocok = k
            .tipe
            .iter()
            .find(|t| t.nama.to_lowercase() == nama_tipe.to_lowercase());
        if cocok.is_none() {
            let ada: Vec<&str> = k.tipe.iter().map(|t| t.nama.as_str()).collect();
            let ada = if ada.is_empty() {
                "Properti ini belum punya tipe kamar.".to_owned()
            } else {
                format!("Yang ada: {}.", ada.join(", "))
            };
            b.salah(
                Kolom::Tipe,
                format!("Tipe ini belum ada. Buat dulu di halaman Tipe kamar. {ada}"),
            );
        }
        cocok
    };

    // Kamar yang sudah ada tidak pernah diubah oleh impor. Yang berbeda disebutkan.
    if let Some(ada) = k
        .kamar
        .iter()
        .find(|r| r.nomor.eq_ignore_ascii_case(&nomor))
    {
        const BEDA: &str = "Ubah di halaman kamar, atau kosongkan sel ini.";
        let harga_ada = ada.harga_khusus.unwrap_or_else(|| {
            let tipe = k.tipe.iter().find(|t| t.id == ada.tipe_id);
            tipe.map_or(0, |t| t.harga)
        });
        if lantai.is_some_and(|l| l != ada.lantai) {
            b.salah(
                Kolom::Lantai,
                format!("Kamar ini sudah tercatat di lantai {}. {BEDA}", ada.lantai),
            );
        }
        if tipe.is_some_and(|t| t.id != ada.tipe_id) {
            b.salah(
                Kolom::Tipe,
                format!("Kamar ini sudah tercatat dengan tipe lain. {BEDA}"),
            );
        }
        if harga.is_some_and(|h| h != harga_ada) {
            b.salah(
                Kolom::HargaKamar,
                format!("Kamar ini sudah tercatat dengan harga lain. {BEDA}"),
            );
        }
        return Ok(Some((Kamarnya::Ada(ada.id), harga_ada)));
    }

    let lantai = match lantai {
        Some(l) => b
            .terima(
                lantai_ada("lantai", l, k.jumlah_lantai),
                Some(Kolom::Lantai),
            )?
            .map(|()| l),
        None if k.jumlah_lantai == 1 && !b.isi.contains_key(&Kolom::Lantai) => Some(1),
        None => {
            if !b.isi.contains_key(&Kolom::Lantai) {
                b.salah(Kolom::Lantai, "Isi lantainya, karena kamar ini belum ada.");
            }
            None
        }
    };
    let tipe = match (tipe, k.tipe.as_slice()) {
        (Some(t), _) => Some(t),
        (None, [satu]) if nama_tipe.is_empty() => Some(satu),
        (None, _) => {
            if nama_tipe.is_empty() {
                b.salah(Kolom::Tipe, "Isi tipenya, karena kamar ini belum ada.");
            }
            None
        }
    };
    let (Some(lantai), Some(tipe)) = (lantai, tipe) else {
        return Ok(None);
    };
    let baru = KamarBaru {
        tipe: tipe.id,
        lantai,
        harga_khusus: harga.filter(|h| *h != tipe.harga),
    };
    Ok(Some((Kamarnya::Baru(baru), harga.unwrap_or(tipe.harga))))
}

fn periksa_penghuni(
    b: &mut Baris<'_>,
    harga_kamar: i64,
    hari_ini: Date,
) -> Result<Option<(IsiPenghuni, IsiKontrak)>, Galat> {
    let nama = b.teks(Kolom::Nama);
    if nama.is_empty() {
        if let Some(k) = Kolom::PENGHUNI.into_iter().find(|k| b.isi.contains_key(k)) {
            b.salah(
                Kolom::Nama,
                format!(
                    "Isi nama penghuninya, atau kosongkan kolom \"{}\".",
                    k.judul()
                ),
            );
        }
        return Ok(None);
    }
    let hp = |b: &Baris<'_>, k: Kolom| b.isi.get(&k).map(|s| baca_hp(s)).unwrap_or_default();
    let ada_wali = [Kolom::WaliNama, Kolom::WaliNomorHp]
        .iter()
        .any(|k| b.isi.contains_key(k));
    let data = IsianPenghuni {
        nama,
        nomor_hp: hp(b, Kolom::NomorHp),
        wali: ada_wali.then(|| IsianWali {
            nama: b.teks(Kolom::WaliNama),
            nomor_hp: hp(b, Kolom::WaliNomorHp),
        }),
    };
    let data = b.terima(data.periksa(), None)?;

    let salah_sebelumnya = b.galat.len();
    if !b.isi.contains_key(&Kolom::Mulai) {
        b.salah(Kolom::Mulai, "Isi tanggal mulai tinggalnya.");
    }
    let mulai = b.tanggal(Kolom::Mulai);
    let sampai = b.tanggal(Kolom::Sampai);
    let tagih_sejak = b.tanggal(Kolom::TagihSejak);
    let tanggal_tagih = b.baca(Kolom::TanggalTagih, baca_bulat, "Tulis angka 1 sampai 31.");
    let periode = b.baca(Kolom::Periode, baca_periode, "Tulis 1, 3, 6, atau 12.");
    let harga = b.rupiah(Kolom::HargaSewa);
    let jaminan = b.rupiah(Kolom::Jaminan);
    let Some(mulai) = mulai.filter(|_| b.galat.len() == salah_sebelumnya) else {
        return Ok(None);
    };
    let kontrak = RencanaKontrak {
        mulai,
        sampai,
        periode_bulan: periode.unwrap_or(1),
        tanggal_tagih,
        tagih_sejak,
        harga: harga.unwrap_or(harga_kamar),
        jaminan: jaminan.unwrap_or(0),
    }
    .periksa(Uuid::nil(), hari_ini);
    let kontrak = b.terima(kontrak, None)?;
    Ok(data.zip(kontrak))
}

fn periksa(tabel: &Tabel, judul: &Judul, k: &Keadaan) -> Result<Vec<Hasil>, Galat> {
    let mut hasil: Vec<Hasil> = Vec::new();
    let mut nomor_file: HashMap<String, usize> = HashMap::new();
    let mut jumlah_kamar = k.kamar.len();
    for (i, sel) in tabel.iter().enumerate().skip(judul.baris + 1) {
        let isi: HashMap<Kolom, &Sel> = judul
            .kolom
            .iter()
            .filter_map(|(letak, kolom)| Some((*kolom, sel.get(*letak)?)))
            .filter(|(_, s)| !s.kosong())
            .collect();
        if isi.is_empty() {
            continue;
        }
        let mut b = Baris {
            isi,
            galat: Vec::new(),
        };
        let nomor = b.teks(Kolom::Nomor);
        let kamar = periksa_kamar(&mut b, k)?;
        if !nomor.is_empty() {
            match nomor_file.get(&nomor.to_lowercase()) {
                Some(lain) => b.salah(
                    Kolom::Nomor,
                    format!("Kamar ini sudah ada di baris {lain}."),
                ),
                None => {
                    nomor_file.insert(nomor.to_lowercase(), i + 1);
                }
            }
        }
        if let Some((Kamarnya::Baru(_), _)) = kamar {
            jumlah_kamar += 1;
            if jumlah_kamar > KAMAR_PER_PROPERTI {
                b.salah(
                    Kolom::Nomor,
                    "Satu properti paling banyak 100 kamar. Baris ini melewatinya.",
                );
            }
        }
        let harga = kamar.as_ref().map_or(0, |(_, h)| *h);
        let penghuni = periksa_penghuni(&mut b, harga, k.hari_ini)?;
        if let Some((Kamarnya::Ada(id), _)) = &kamar
            && k.terisi.contains(id)
            && b.isi.contains_key(&Kolom::Nama)
        {
            b.salah(
                Kolom::Nama,
                "Kamar ini sudah punya penghuni. Akhiri kontraknya dulu, atau hapus baris ini.",
            );
        }
        let kamar = kamar.map(|(k, _)| k);
        hasil.push(Hasil {
            tampil: BarisImpor {
                baris: i + 1,
                nomor: nomor.chars().take(20).collect(),
                kamar_baru: matches!(kamar, Some(Kamarnya::Baru(_))),
                penghuni: penghuni.as_ref().map(|(p, t)| PenghuniImpor {
                    nama: p.nama.clone(),
                    sudah_tercatat: false,
                    mulai: t.mulai,
                    tagih_sejak: t.tagih_sejak,
                    harga: t.harga,
                    periode_bulan: t.periode_bulan,
                    jaminan: t.jaminan,
                }),
                galat: b.galat,
            },
            kamar,
            penghuni,
        });
    }
    if hasil.is_empty() {
        return Err(Galat::Isian(
            "berkas",
            "File ini hanya berisi judul kolom. Isi datanya di bawah judul itu.",
        ));
    }
    Ok(hasil)
}

/// Orang yang sama bila nama dan nomor HP-nya sama.
fn orang(nama: &str, nomor_hp: &str) -> (String, String) {
    (nama.to_lowercase(), nomor_hp.to_owned())
}

type Orang = HashMap<(String, String), Uuid>;

async fn sudah_tercatat(ruang: &mut Ruang, hasil: &mut [Hasil]) -> Result<Orang, Galat> {
    let nomor: Vec<String> = hasil
        .iter()
        .filter_map(|h| Some(h.penghuni.as_ref()?.0.nomor_hp.clone()))
        .collect();
    let mut lama = Orang::new();
    for (id, nama, nomor_hp) in ruang.penghuni_bernomor(&nomor).await? {
        lama.insert(orang(&nama, &nomor_hp), id);
    }
    for h in hasil {
        if let (Some((p, _)), Some(tampil)) = (&h.penghuni, &mut h.tampil.penghuni) {
            tampil.sudah_tercatat = lama.contains_key(&orang(&p.nama, &p.nomor_hp));
        }
    }
    Ok(lama)
}

// ── Menyimpan ───────────────────────────────────────────────────────────────

/// Semua baris harus sudah benar, dan propertinya sudah dikunci.
async fn simpan(
    ruang: &mut Ruang,
    properti: Uuid,
    hasil: &[Hasil],
    mut orang_lama: Orang,
    hari_ini: Date,
) -> Result<(), Galat> {
    let mut per_tipe: HashMap<Uuid, Vec<(i16, String)>> = HashMap::new();
    for h in hasil {
        if let Some(Kamarnya::Baru(k)) = &h.kamar {
            let daftar = per_tipe.entry(k.tipe).or_default();
            daftar.push((k.lantai, h.tampil.nomor.clone()));
        }
    }
    for (tipe, kamar) in per_tipe {
        ruang.tambah_kamar(properti, tipe, &kamar, hari_ini).await?;
    }
    let semua = ruang.kamar(properti).await?;
    let id: HashMap<&str, Uuid> = aktif(&semua).map(|k| (k.nomor.as_str(), k.id)).collect();
    let harga: Vec<(Uuid, i64)> = hasil
        .iter()
        .filter_map(|h| match &h.kamar {
            Some(Kamarnya::Baru(k)) => Some((*id.get(h.tampil.nomor.as_str())?, k.harga_khusus?)),
            _ => None,
        })
        .collect();
    ruang.atur_harga_khusus(&harga).await?;

    for h in hasil {
        let (Some(kamar), Some((data, kontrak))) = (&h.kamar, &h.penghuni) else {
            continue;
        };
        let kamar = match kamar {
            Kamarnya::Ada(id) => *id,
            Kamarnya::Baru(_) => *id
                .get(h.tampil.nomor.as_str())
                .ok_or(Galat::TidakDitemukan)?,
        };
        let kunci = orang(&data.nama, &data.nomor_hp);
        let penghuni = match orang_lama.get(&kunci) {
            Some(id) => *id,
            None => {
                let id = ruang.buat_penghuni(data, VERSI_PERSETUJUAN).await?;
                orang_lama.insert(kunci, id);
                id
            }
        };
        let kontrak = IsiKontrak {
            kamar,
            ..kontrak.clone()
        };
        let id = ruang
            .buat_kontrak(penghuni, &kontrak, Status::Aktif)
            .await?;
        ruang.terbitkan(id, hari_ini).await?;
    }
    Ok(())
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PilihanImpor {
    /// Salah berarti hanya pratinjau.
    simpan: bool,
    /// Semua penghuni di file ini, atau walinya, sudah menyetujui pemberitahuan data pribadi.
    setuju_data: bool,
}

/// Periksa file, lalu simpan bila diminta dan semua barisnya benar.
///
/// Bila ada satu saja baris yang salah, tidak ada yang disimpan dan
/// kesalahannya disebutkan per baris.
#[utoipa::path(post, path = "/organisasi/{organisasi}/properti/{properti}/impor", operation_id = "imporData",
    params(("organisasi" = Uuid, Path), ("properti" = Uuid, Path), PilihanImpor),
    request_body(content = IsiBerkas, content_type = "application/octet-stream", description = "CSV atau XLSX, paling besar 1 MB"),
    responses(
    (status = 200, body = HasilImpor),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn impor(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    pilihan: Result<Query<PilihanImpor>, QueryRejection>,
    isi: Result<Bytes, BytesRejection>,
) -> Result<Json<HasilImpor>, Galat> {
    let (_, properti) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .bangunan(properti, None)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    // Sambungan database tidak ditahan selama file dibaca.
    drop(ruang);

    let Query(pilihan) = pilihan.map_err(|_| Galat::PermintaanRusak)?;
    let isi = isi.map_err(|_| Galat::Isian("berkas", "Filenya paling besar 1 MB."))?;
    let tabel = tokio::task::spawn_blocking(move || tabel::baca(&isi))
        .await
        .map_err(|e| Galat::Berkas(e.into()))?
        .map_err(|pesan| Galat::Isian("berkas", pesan))?;
    let judul = baca_judul(&tabel)?;

    let mut ruang = saya.ruang(&app).await?;
    let b = ruang
        .kunci_bangunan(properti)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    let hari_ini = b.zona_waktu.0.tanggal(Timestamp::now());
    let mut kamar = ruang.kamar(properti).await?;
    kamar.retain(|k| !k.diarsipkan);
    let keadaan = Keadaan {
        jumlah_lantai: b.jumlah_lantai,
        tipe: ruang.tipe_kamar(properti).await?,
        kamar,
        terisi: ruang
            .hunian(properti)
            .await?
            .into_iter()
            .map(|h| h.kamar_id)
            .collect(),
        hari_ini,
    };
    let mut hasil = periksa(&tabel, &judul, &keadaan)?;
    let orang_lama = sudah_tercatat(&mut ruang, &mut hasil).await?;

    let jumlah = |saring: fn(&Hasil) -> bool| hasil.iter().filter(|h| saring(h)).count();
    let baris_salah = jumlah(|h| !h.tampil.galat.is_empty());
    let kamar_baru = jumlah(|h| h.tampil.kamar_baru);
    let penghuni_baru = jumlah(|h| h.penghuni.is_some());
    let tersimpan = pilihan.simpan && baris_salah == 0;
    if tersimpan {
        if penghuni_baru > 0 && !pilihan.setuju_data {
            return Err(Galat::Isian(
                "setuju_data",
                "Data hanya boleh disimpan setelah semua penghuni atau walinya setuju.",
            ));
        }
        if kamar_baru + penghuni_baru == 0 {
            return Err(Galat::Isian(
                "berkas",
                "Semua kamar di file ini sudah tercatat, jadi tidak ada yang disimpan.",
            ));
        }
        periksa_batas_kamar(&mut ruang, &saya, kamar_baru).await?;
        simpan(&mut ruang, properti, &hasil, orang_lama, hari_ini).await?;
        ruang
            .catat(
                "data_diimpor",
                &format!(
                    "{kamar_baru} kamar dan {penghuni_baru} penghuni ke {}",
                    b.nama
                ),
            )
            .await?;
        ruang.simpan().await?;
    }
    Ok(Json(HasilImpor {
        tersimpan,
        kamar_baru,
        penghuni_baru,
        baris_salah,
        kolom_dilewati: judul.dilewati,
        baris: hasil.into_iter().map(|h| h.tampil).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judul_kolom_dikenali_dan_tidak_ada_yang_kembar() {
        for k in Kolom::SEMUA {
            assert_eq!(Kolom::cari(k.judul()), Some(k));
            for lain in k.sebutan_lain() {
                assert_eq!(Kolom::cari(lain), Some(k), "{lain}");
            }
        }
        assert_eq!(Kolom::cari(" NO. KAMAR "), Some(Kolom::Nomor));
        assert_eq!(Kolom::cari("Nomor KTP"), None);
    }

    #[test]
    fn contoh_untuk_pengguna_memuat_semua_kolom() {
        let isi = include_bytes!("../../../apps/web/public/contoh-impor.csv");
        let tabel = tabel::baca(isi).expect("contoh terbaca");
        let judul = baca_judul(&tabel).expect("judul lengkap");
        assert_eq!(judul.kolom.len(), Kolom::SEMUA.len());
        assert!(judul.dilewati.is_empty());
    }
}
