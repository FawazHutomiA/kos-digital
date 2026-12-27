//! Laporan owner dan ekspornya ke CSV.
//!
//! Setiap jumlah di dasbor dihitung dari baris yang sama dengan yang diekspor,
//! jadi keduanya tidak mungkin berbeda.

use std::collections::HashMap;

use axum::{
    Json,
    body::Body,
    extract::{Query, State, rejection::QueryRejection},
    http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
    response::Response,
};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_db::{
    kontrak::Lingkup,
    ruang::{Properti, Ruang},
    tagihan::{Metode, Pembayaran},
};
use kos_domain::{
    kontrak::{Status, hitung_jaminan, ketentuan_pada},
    kos::{JenisBarang, Zona},
    langganan::Laporan as Tingkat,
    laporan::{UMUR, kelompok_umur, tinggal_pada},
    tagihan::Bayar,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    galat::IsiGalat,
    kos::Jenis,
    kuitansi::nomor_kuitansi,
    masuk::{Anggota, Jalur},
    organisasi::OWNER,
    perawatan::{Bulan, Kategori},
    tabel::{Tulis, tulis},
    tagihan::{StatusTagihan, posisi},
};

const BULAN_TREN: i64 = 6;
const BARANG_TERATAS: usize = 10;

// ── Baris laporan ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pos {
    Tunai,
    Transfer,
    Online,
    /// Tagihan yang dilunasi dari uang jaminan.
    Jaminan,
    /// Potongan jaminan untuk kerusakan.
    GantiRugi,
    Keluar(Kategori),
}

impl Pos {
    fn nama(self) -> &'static str {
        match self {
            Self::Tunai => "Pembayaran tunai",
            Self::Transfer => "Pembayaran transfer",
            Self::Online => "Pembayaran online",
            Self::Jaminan => "Tagihan dipotong dari jaminan",
            Self::GantiRugi => "Ganti rugi dari jaminan",
            Self::Keluar(k) => k.nama(),
        }
    }
}

/// Satu uang masuk atau keluar.
struct Transaksi {
    tanggal: Date,
    properti: Uuid,
    nama_properti: String,
    nomor: Option<String>,
    penghuni: Option<String>,
    pos: Pos,
    keterangan: String,
    jumlah: i64,
}

/// Semua uang dalam rentang itu, urut tanggal. `ke` tidak ikut.
async fn transaksi(ruang: &mut Ruang, dari: Date, ke: Date) -> Result<Vec<Transaksi>, Galat> {
    let masuk = ruang.pembayaran_sah(dari, ke).await?;
    let kembali = ruang.dikembalikan(dari, ke).await?;
    let ganti_rugi = ruang.potongan_keluar(dari, ke).await?;
    let keluar = ruang.daftar_pengeluaran(dari, ke).await?;
    let bayar = |p: Pembayaran, tanggal: Date, jumlah: i64, awalan: &str| Transaksi {
        tanggal,
        properti: p.properti_id,
        nama_properti: p.nama_properti,
        nomor: Some(p.nomor),
        penghuni: Some(p.nama),
        pos: match p.metode {
            Metode::Tunai => Pos::Tunai,
            Metode::Transfer => Pos::Transfer,
            Metode::Jaminan => Pos::Jaminan,
            Metode::Online => Pos::Online,
        },
        keterangan: p
            .nomor_kuitansi
            .map(|n| format!("{awalan} {}", nomor_kuitansi(n)))
            .unwrap_or_default(),
        jumlah,
    };
    let mut semua: Vec<Transaksi> = masuk
        .into_iter()
        .map(|p| {
            let (tanggal, jumlah) = (p.tanggal, p.jumlah);
            bayar(p, tanggal, jumlah, "Kuitansi")
        })
        // Mengurangi pemasukan pada hari uangnya dikembalikan, jadi laporan bulan
        // yang sudah lewat tidak berubah.
        .chain(
            kembali
                .into_iter()
                .map(|(p, tanggal, jumlah)| bayar(p, tanggal, -jumlah, "Pengembalian")),
        )
        .chain(ganti_rugi.into_iter().map(|p| {
            // Yang melebihi jaminan menjadi tagihan, dan terhitung saat dibayar.
            let h = hitung_jaminan(p.jaminan, [p.potongan]);
            Transaksi {
                tanggal: p.berakhir,
                properti: p.properti_id,
                nama_properti: p.nama_properti,
                nomor: Some(p.nomor),
                penghuni: Some(p.nama),
                pos: Pos::GantiRugi,
                keterangan: "Potongan saat keluar".to_owned(),
                jumlah: h.potongan - h.kurang,
            }
        }))
        .chain(
            keluar
                .into_iter()
                .filter(|p| p.alasan_batal.is_none())
                .map(|p| Transaksi {
                    tanggal: p.tanggal,
                    properti: p.properti_id,
                    nama_properti: p.nama_properti,
                    nomor: p.nomor,
                    penghuni: None,
                    pos: Pos::Keluar(Kategori::dari_teks(&p.kategori)),
                    keterangan: p.catatan,
                    jumlah: p.jumlah,
                }),
        )
        .filter(|t| t.jumlah != 0)
        .collect();
    semua.sort_by_key(|t| t.tanggal);
    Ok(semua)
}

/// Satu tagihan yang lewat jatuh tempo.
struct Tunggakan {
    properti: Uuid,
    nomor: String,
    penghuni: String,
    jatuh_tempo: Date,
    hari: i32,
    sisa: i64,
}

/// Hitungannya sama dengan halaman tagihan, dari yang paling lama menunggak.
async fn tunggakan(ruang: &mut Ruang) -> Result<Vec<Tunggakan>, Galat> {
    let kontrak = ruang.daftar_kontrak(Lingkup::Semua).await?;
    let buku = ruang.semua_buku(None).await?;
    let zona = ruang.semua_zona().await?;
    let kini = Timestamp::now();
    let kosong: (Vec<_>, Vec<Bayar>) = Default::default();
    let mut semua = Vec::new();
    for k in kontrak {
        let Some(zona) = zona.get(&k.properti_id) else {
            continue;
        };
        if k.status.0 == Status::Usulan {
            continue;
        }
        let hari_ini = zona.0.tanggal(kini);
        let (tagihan, bayar) = buku.get(&k.id).unwrap_or(&kosong);
        let p = posisi(tagihan, bayar, hari_ini);
        for (t, (status, denda, terbayar)) in tagihan.iter().zip(p.tagihan) {
            if status == StatusTagihan::Menunggak {
                semua.push(Tunggakan {
                    properti: k.properti_id,
                    nomor: k.nomor.clone(),
                    penghuni: k.nama.clone(),
                    jatuh_tempo: t.dari,
                    hari: (hari_ini - t.dari).get_days(),
                    sisa: t.jumlah + denda - terbayar,
                });
            }
        }
    }
    semua.sort_by_key(|t| t.jatuh_tempo);
    Ok(semua)
}

struct KamarHuni {
    properti: Uuid,
    nomor: String,
    lantai: i16,
    tipe: String,
    /// Nama penghuni dan harga sewanya per bulan.
    penghuni: Option<(String, i64)>,
}

/// Keadaan setiap kamar pada satu tanggal.
async fn hunian(ruang: &mut Ruang, tanggal: Date) -> Result<Vec<KamarHuni>, Galat> {
    let zona = ruang.semua_zona().await?;
    let ketentuan = ruang.semua_ketentuan().await?;
    let mut dihuni: HashMap<Uuid, (String, i64)> = HashMap::new();
    for k in ruang.daftar_kontrak(Lingkup::Semua).await? {
        if !matches!(k.status.0, Status::Aktif | Status::Selesai)
            || !tinggal_pada(k.mulai, k.berakhir, tanggal)
        {
            continue;
        }
        let semua = ketentuan.get(&k.id).map_or(&[][..], Vec::as_slice);
        let berlaku: Vec<Date> = semua.iter().map(|t| t.berlaku).collect();
        if let Some(t) = ketentuan_pada(&berlaku, tanggal).and_then(|i| semua.get(i)) {
            // Pada hari pergantian penghuni, yang terbaru yang dihitung.
            dihuni.entry(t.kamar_id).or_insert((k.nama, t.harga));
        }
    }
    let ada = |k: &kos_db::laporan::KamarTercatat| {
        let hari = |t: Timestamp| zona.get(&k.properti_id).map(|z| z.0.tanggal(t));
        hari(k.dibuat_pada).is_some_and(|t| t <= tanggal)
            && k.diarsipkan_pada
                .is_none_or(|t| hari(t).is_some_and(|t| t > tanggal))
    };
    Ok(ruang
        .semua_kamar()
        .await?
        .into_iter()
        .filter_map(|k| {
            let penghuni = dihuni.remove(&k.id);
            // Kamar bisa dicatat setelah penghuninya masuk, misalnya dari impor.
            (penghuni.is_some() || ada(&k)).then_some(KamarHuni {
                properti: k.properti_id,
                nomor: k.nomor,
                lantai: k.lantai,
                tipe: k.tipe,
                penghuni,
            })
        })
        .collect())
}

/// Barang yang diservis dalam setahun, dari yang paling mahal.
async fn barang_boros(ruang: &mut Ruang, sampai: Date) -> Result<Vec<BarangBoros>, Galat> {
    let ke = sampai.saturating_add(1.day());
    let mut semua: Vec<BarangBoros> = Vec::new();
    let mut letak: HashMap<Uuid, usize> = HashMap::new();
    for p in ruang
        .daftar_pengeluaran(ke.saturating_sub(1.year()), ke)
        .await?
    {
        let (Some(barang), Some(kamar), Some(nomor), Some(jenis)) = (
            p.barang_id,
            p.kamar_id,
            p.nomor,
            p.jenis.as_deref().and_then(JenisBarang::dari_teks),
        ) else {
            continue;
        };
        if p.alasan_batal.is_some() {
            continue;
        }
        let i = *letak.entry(barang).or_insert_with(|| {
            semua.push(BarangBoros {
                properti: p.properti_id,
                nama_properti: p.nama_properti,
                kamar,
                nomor,
                jenis: jenis.into(),
                kali: 0,
                biaya: 0,
            });
            semua.len() - 1
        });
        semua[i].kali += 1;
        semua[i].biaya += p.jumlah;
    }
    semua.sort_by_key(|b| std::cmp::Reverse((b.biaya, b.kali)));
    Ok(semua)
}

// ── Dasbor ──────────────────────────────────────────────────────────────────

/// Rupiah, kecuali jumlah kamar.
#[derive(Debug, Default, Clone, Copy, Serialize, ToSchema)]
pub struct Angka {
    pub kamar: i64,
    pub terisi: i64,
    pub tunai: i64,
    pub transfer: i64,
    pub online: i64,
    /// Tagihan yang dilunasi dari uang jaminan.
    pub jaminan: i64,
    /// Potongan jaminan untuk kerusakan.
    pub ganti_rugi: i64,
    pub pemasukan: i64,
    pub pengeluaran: i64,
    pub laba: i64,
    /// Selalu keadaan hari ini, termasuk denda.
    pub tunggakan: i64,
}

impl Angka {
    fn tambah(&mut self, t: &Transaksi) {
        let pos = match t.pos {
            Pos::Tunai => &mut self.tunai,
            Pos::Transfer => &mut self.transfer,
            Pos::Online => &mut self.online,
            Pos::Jaminan => &mut self.jaminan,
            Pos::GantiRugi => &mut self.ganti_rugi,
            Pos::Keluar(_) => {
                self.pengeluaran += t.jumlah;
                self.laba -= t.jumlah;
                return;
            }
        };
        *pos += t.jumlah;
        self.pemasukan += t.jumlah;
        self.laba += t.jumlah;
    }
}

#[derive(Serialize, ToSchema)]
pub struct LaporanProperti {
    pub id: Uuid,
    pub nama: String,
    pub angka: Angka,
}

#[derive(Serialize, ToSchema)]
pub struct JumlahKategori {
    pub kategori: Kategori,
    pub jumlah: i64,
}

#[derive(Serialize, ToSchema)]
pub struct KelompokUmur {
    /// Hari setelah jatuh tempo.
    pub dari: i32,
    /// Kosong berarti tanpa batas.
    #[schema(required = true)]
    pub sampai: Option<i32>,
    pub tagihan: i64,
    pub jumlah: i64,
}

#[derive(Serialize, ToSchema)]
pub struct BarangBoros {
    pub properti: Uuid,
    pub nama_properti: String,
    pub kamar: Uuid,
    pub nomor: String,
    pub jenis: Jenis,
    pub kali: i64,
    pub biaya: i64,
}

#[derive(Serialize, ToSchema)]
pub struct UangBulan {
    pub bulan: String,
    pub pemasukan: i64,
    pub pengeluaran: i64,
    pub laba: i64,
}

#[derive(Serialize, ToSchema)]
pub struct Laporan {
    /// Tahun dan bulan yang ditampilkan.
    pub bulan: String,
    /// Tanggal hari ini di Jakarta.
    #[schema(value_type = String, format = Date)]
    pub hari_ini: Date,
    /// Hunian dan barang boros dihitung pada tanggal ini: hari ini, atau akhir bulannya.
    #[schema(value_type = String, format = Date)]
    pub per_tanggal: Date,
    pub jumlah: Angka,
    pub properti: Vec<LaporanProperti>,
    /// Dari yang terbesar.
    pub pengeluaran: Vec<JumlahKategori>,
    /// Tunggakan hari ini, dari yang paling baru.
    pub umur: Vec<KelompokUmur>,
    /// Salah berarti `barang` dan `tren` kosong dan tidak ada unduhan, karena paketnya ringkas.
    pub lengkap: bool,
    /// Sepuluh barang dengan biaya servis terbesar dalam setahun.
    pub barang: Vec<BarangBoros>,
    /// Enam bulan sampai bulan yang ditampilkan.
    pub tren: Vec<UangBulan>,
}

/// Bulan yang diminta: awalnya, awal bulan berikutnya, dan hari ini.
fn rentang(bulan: Result<Query<Bulan>, QueryRejection>) -> Result<(Date, Date, Date), Galat> {
    const SALAH: Galat = Galat::Isian("bulan", "Pilih bulannya lagi.");
    let hari_ini = Zona::Wib.tanggal(Timestamp::now());
    let dari = bulan.map_err(|_| SALAH)?.0.awal(hari_ini).ok_or(SALAH)?;
    if dari > hari_ini {
        return Err(Galat::Isian("bulan", "Bulan ini belum dimulai."));
    }
    let ke = dari.checked_add(1.month()).map_err(|_| SALAH)?;
    Ok((dari, ke, hari_ini))
}

fn akhir(ke: Date, hari_ini: Date) -> Date {
    ke.saturating_sub(1.day()).min(hari_ini)
}

fn teks_bulan(t: Date) -> String {
    t.strftime("%Y-%m").to_string()
}

fn per_properti(
    properti: Vec<Properti>,
    transaksi: &[Transaksi],
    tunggakan: &[Tunggakan],
    hunian: &[KamarHuni],
) -> Vec<LaporanProperti> {
    properti
        .into_iter()
        .map(|p| {
            let mut angka = Angka::default();
            for t in transaksi.iter().filter(|t| t.properti == p.id) {
                angka.tambah(t);
            }
            for k in hunian.iter().filter(|k| k.properti == p.id) {
                angka.kamar += 1;
                angka.terisi += i64::from(k.penghuni.is_some());
            }
            angka.tunggakan = tunggakan
                .iter()
                .filter(|t| t.properti == p.id)
                .map(|t| t.sisa)
                .sum();
            LaporanProperti {
                id: p.id,
                nama: p.nama,
                angka,
            }
        })
        .collect()
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/laporan", operation_id = "bukaLaporan",
    params(("organisasi" = Uuid, Path), Bulan), responses(
    (status = 200, body = Laporan),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn buka(
    State(app): State<Aplikasi>,
    saya: Anggota,
    bulan: Result<Query<Bulan>, QueryRejection>,
) -> Result<Json<Laporan>, Galat> {
    saya.wajib(OWNER)?;
    saya.wajib_laporan(Tingkat::Ringkas)?;
    let lengkap = saya.wajib_laporan(Tingkat::Lengkap).is_ok();
    let (dari, ke, hari_ini) = rentang(bulan)?;
    let per_tanggal = akhir(ke, hari_ini);
    let mut ruang = saya.ruang(&app).await?;
    let awal_tren = dari.saturating_sub((BULAN_TREN - 1).months());
    let semua = transaksi(&mut ruang, awal_tren, ke).await?;
    let tunggakan = tunggakan(&mut ruang).await?;
    let hunian = hunian(&mut ruang, per_tanggal).await?;
    let mut barang = barang_boros(&mut ruang, per_tanggal).await?;
    barang.truncate(if lengkap { BARANG_TERATAS } else { 0 });

    let tren = (0..if lengkap { BULAN_TREN } else { 0 })
        .map(|n| {
            let bulan = teks_bulan(awal_tren.saturating_add(n.months()));
            let mut angka = Angka::default();
            for t in semua.iter().filter(|t| teks_bulan(t.tanggal) == bulan) {
                angka.tambah(t);
            }
            UangBulan {
                bulan,
                pemasukan: angka.pemasukan,
                pengeluaran: angka.pengeluaran,
                laba: angka.laba,
            }
        })
        .collect();

    let bulan_ini: Vec<Transaksi> = semua.into_iter().filter(|t| t.tanggal >= dari).collect();
    let properti = ruang.properti(None).await?;
    let properti = per_properti(properti, &bulan_ini, &tunggakan, &hunian);

    let mut jumlah = Angka::default();
    for t in &bulan_ini {
        jumlah.tambah(t);
    }
    jumlah.tunggakan = tunggakan.iter().map(|t| t.sisa).sum();
    jumlah.kamar = hunian.len() as i64;
    jumlah.terisi = hunian.iter().filter(|k| k.penghuni.is_some()).count() as i64;

    let mut pengeluaran: Vec<JumlahKategori> = Kategori::SEMUA
        .into_iter()
        .map(|kategori| JumlahKategori {
            kategori,
            jumlah: bulan_ini
                .iter()
                .filter(|t| t.pos == Pos::Keluar(kategori))
                .map(|t| t.jumlah)
                .sum(),
        })
        .filter(|k| k.jumlah > 0)
        .collect();
    pengeluaran.sort_by_key(|k| std::cmp::Reverse(k.jumlah));

    let mut umur = UMUR.map(|(dari, sampai)| KelompokUmur {
        dari,
        sampai,
        tagihan: 0,
        jumlah: 0,
    });
    for t in &tunggakan {
        if let Some(i) = kelompok_umur(t.hari) {
            umur[i].tagihan += 1;
            umur[i].jumlah += t.sisa;
        }
    }

    Ok(Json(Laporan {
        bulan: teks_bulan(dari),
        hari_ini,
        per_tanggal,
        jumlah,
        properti,
        pengeluaran,
        umur: umur.into(),
        lengkap,
        barang,
        tren,
    }))
}

// ── Ekspor ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisLaporan {
    /// Satu baris untuk setiap properti.
    Ringkasan,
    /// Semua uang masuk dan keluar dalam bulan itu.
    Transaksi,
    /// Tagihan yang lewat jatuh tempo hari ini.
    Tunggakan,
    /// Keadaan setiap kamar.
    Hunian,
    /// Biaya servis setiap barang dalam setahun.
    Barang,
}

impl JenisLaporan {
    fn teks(self) -> &'static str {
        match self {
            Self::Ringkasan => "ringkasan",
            Self::Transaksi => "transaksi",
            Self::Tunggakan => "tunggakan",
            Self::Hunian => "hunian",
            Self::Barang => "barang",
        }
    }
}

/// CSV dengan pemisah titik koma. Pengunduhannya dicatat di riwayat, karena sebagian memuat nama penghuni.
#[utoipa::path(get, path = "/organisasi/{organisasi}/laporan/{jenis}", operation_id = "unduhLaporan",
    params(("organisasi" = Uuid, Path), ("jenis" = inline(JenisLaporan), Path), Bulan), responses(
    (status = 200, body = String, content_type = "text/csv"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn unduh(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, JenisLaporan)>,
    bulan: Result<Query<Bulan>, QueryRejection>,
) -> Result<Response, Galat> {
    let (_, jenis) = jalur;
    saya.wajib(OWNER)?;
    saya.wajib_laporan(Tingkat::Lengkap)?;
    let (dari, ke, hari_ini) = rentang(bulan)?;
    let per_tanggal = akhir(ke, hari_ini);
    let mut ruang = saya.ruang(&app).await?;
    let properti = ruang.properti(None).await?;
    let nama: HashMap<Uuid, String> = properti.iter().map(|p| (p.id, p.nama.clone())).collect();
    let nama = |id: Uuid| Tulis::from(nama.get(&id).cloned());
    let isi = match jenis {
        JenisLaporan::Ringkasan => {
            let transaksi = transaksi(&mut ruang, dari, ke).await?;
            let tunggakan = tunggakan(&mut ruang).await?;
            let hunian = hunian(&mut ruang, per_tanggal).await?;
            let baris = per_properti(properti, &transaksi, &tunggakan, &hunian);
            tulis(
                &[
                    "Bulan",
                    "Properti",
                    "Kamar",
                    "Terisi",
                    "Tunai",
                    "Transfer",
                    "Online",
                    "Dari jaminan",
                    "Ganti rugi",
                    "Pemasukan",
                    "Pengeluaran",
                    "Laba",
                    "Tunggakan hari ini",
                ],
                baris.into_iter().map(|p| {
                    let a = p.angka;
                    let mut baris = vec![teks_bulan(dari).into(), p.nama.into()];
                    baris.extend(
                        [
                            a.kamar,
                            a.terisi,
                            a.tunai,
                            a.transfer,
                            a.online,
                            a.jaminan,
                            a.ganti_rugi,
                            a.pemasukan,
                            a.pengeluaran,
                            a.laba,
                            a.tunggakan,
                        ]
                        .map(Tulis::from),
                    );
                    baris
                }),
            )
        }
        JenisLaporan::Transaksi => tulis(
            &[
                "Tanggal",
                "Properti",
                "Kamar",
                "Jenis",
                "Penghuni",
                "Keterangan",
                "Masuk",
                "Keluar",
            ],
            transaksi(&mut ruang, dari, ke).await?.into_iter().map(|t| {
                let keluar = matches!(t.pos, Pos::Keluar(_));
                vec![
                    t.tanggal.into(),
                    t.nama_properti.into(),
                    t.nomor.into(),
                    t.pos.nama().into(),
                    t.penghuni.into(),
                    t.keterangan.into(),
                    (!keluar).then_some(t.jumlah).into(),
                    keluar.then_some(t.jumlah).into(),
                ]
            }),
        ),
        JenisLaporan::Tunggakan => tulis(
            &[
                "Properti",
                "Kamar",
                "Penghuni",
                "Jatuh tempo",
                "Lewat hari",
                "Sisa",
            ],
            tunggakan(&mut ruang).await?.into_iter().map(|t| {
                vec![
                    nama(t.properti),
                    t.nomor.into(),
                    t.penghuni.into(),
                    t.jatuh_tempo.into(),
                    i64::from(t.hari).into(),
                    t.sisa.into(),
                ]
            }),
        ),
        JenisLaporan::Hunian => tulis(
            &[
                "Tanggal",
                "Properti",
                "Lantai",
                "Kamar",
                "Tipe",
                "Keadaan",
                "Penghuni",
                "Harga sewa",
            ],
            hunian(&mut ruang, per_tanggal).await?.into_iter().map(|k| {
                let (penghuni, harga) = k.penghuni.unzip();
                vec![
                    per_tanggal.into(),
                    nama(k.properti),
                    i64::from(k.lantai).into(),
                    k.nomor.into(),
                    k.tipe.into(),
                    if harga.is_some() { "Terisi" } else { "Kosong" }.into(),
                    penghuni.into(),
                    harga.into(),
                ]
            }),
        ),
        JenisLaporan::Barang => tulis(
            &[
                "Properti",
                "Kamar",
                "Barang",
                "Servis setahun",
                "Biaya setahun",
            ],
            barang_boros(&mut ruang, per_tanggal)
                .await?
                .into_iter()
                .map(|b| {
                    vec![
                        b.nama_properti.into(),
                        b.nomor.into(),
                        JenisBarang::from(b.jenis).nama().into(),
                        b.kali.into(),
                        b.biaya.into(),
                    ]
                }),
        ),
    };
    let bulan = teks_bulan(dari);
    ruang
        .catat("laporan_diunduh", &format!("{} {bulan}", jenis.teks()))
        .await?;
    ruang.simpan().await?;
    Response::builder()
        .header(CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(
            CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}-{bulan}.csv\"", jenis.teks()),
        )
        .body(Body::from(isi))
        .map_err(|e| Galat::Berkas(e.into()))
}
