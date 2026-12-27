//! Pembayaran online lewat akun Midtrans milik owner.
//!
//! Uangnya langsung masuk ke akun owner. Tom Kos hanya membuatkan halaman bayar,
//! lalu mencatat hasilnya. Pencocokannya ada di `kos_worker::periksa`.

use axum::{Json, extract::State, http::StatusCode};
use jiff::{Timestamp, ToSpan, civil::Date};
use kos_bayar::{Akun, Gagal, Midtrans, Pesanan, UMUR_JAM};
use kos_db::{
    kontrak::Lingkup,
    notifikasi::{Jenis, Kabar, kabari_owner},
    online::{self, AkunMidtrans, IsiKembali, Selisih, StatusKembali, StatusOnline, Transaksi},
    ruang::Ruang,
    tagihan::{Metode, StatusPembayaran},
};
use kos_domain::{akun::Peran, kos::Zona};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Aplikasi, Galat,
    akun::Dibuat,
    galat::IsiGalat,
    kontrak::{dalam_rentang, keterangan_sah, kunci_kontrak, sebutan},
    kos::harga_sah,
    masuk::{Anggota, Isi, Jalur, Masuk},
    notifikasi::kabar as buat_kabar,
    organisasi::OWNER,
    tagihan::{SUDAH_DIPUTUS, bisa_bayar, kabari_bayar, kunci_pembayaran, posisi},
};

/// Batas bawah virtual account di beberapa bank.
const MINIMAL: i64 = 10_000;
/// Halaman bayar baru untuk satu kontrak dalam 24 jam.
const BATAS_SEHARI: i64 = 10;
/// Halaman lama tidak dipakai lagi bila sisa umurnya kurang dari ini.
const SISA_UMUR_MENIT: i64 = 30;

const BELUM_TERSEDIA: Galat = Galat::Bentrok(
    "Pembayaran online belum tersedia di kos ini. Tanyakan cara lain kepada pemilik kos.",
);

fn midtrans(app: &Aplikasi) -> Result<&Midtrans, Galat> {
    app.midtrans.as_ref().ok_or(Galat::Bentrok(
        "Pembayaran online belum disiapkan di Tom Kos.",
    ))
}

/// Yang harus dibayar paling sedikit. Sisa yang kecil dibayar sekaligus.
pub fn minimal(sisa: i64) -> i64 {
    sisa.min(MINIMAL)
}

/// Akunnya sungguhan dan masih diterima Midtrans.
pub async fn menerima(app: &Aplikasi, ruang: &mut Ruang) -> Result<bool, Galat> {
    Ok(app.midtrans.is_some()
        && ruang
            .akun_midtrans()
            .await?
            .is_some_and(|a| !a.uji && !a.ditolak))
}

fn buka_kunci(m: &Midtrans, a: &AkunMidtrans) -> Result<Akun, Galat> {
    let rapat = a.kunci.as_deref().ok_or(BELUM_TERSEDIA)?;
    m.buka(rapat, a.id, a.uji)
        .map_err(|e| Galat::Midtrans(Gagal::Putus(e)))
}

// ── Akun owner ──────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct AkunBayar {
    /// Akun percobaan. Penghuni belum bisa memakainya.
    pub uji: bool,
    /// Empat huruf terakhir server key.
    pub akhiran: String,
    pub disambungkan_oleh: String,
    #[schema(value_type = String, format = DateTime)]
    pub disambungkan_pada: Timestamp,
    /// Midtrans menolak kuncinya, jadi pembayaran online berhenti.
    pub ditolak: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JenisSelisih {
    /// Uang yang masuk tidak sama dengan yang diminta, jadi belum dicatat.
    JumlahBeda,
    /// Lunas di sini, tetapi tidak lunas di Midtrans.
    TidakAda,
    /// Uang yang dikembalikan tidak sama.
    KembaliBeda,
}

#[derive(Serialize, ToSchema)]
pub struct SelisihBayar {
    pub id: Uuid,
    pub kontrak: Uuid,
    pub nama: String,
    pub nomor: String,
    pub nama_properti: String,
    /// Jumlah menurut catatan Tom Kos.
    pub jumlah: i64,
    pub jenis: JenisSelisih,
    /// Jumlah atau pengembalian menurut Midtrans.
    #[schema(required = true)]
    pub jumlah_midtrans: Option<i64>,
    #[schema(value_type = String, format = DateTime)]
    pub dibuat_pada: Timestamp,
}

#[derive(Serialize, ToSchema)]
pub struct BayarOnline {
    /// Fiturnya sudah disiapkan pengelola Tom Kos.
    pub tersedia: bool,
    /// Sesi ini dibuka dengan verifikasi dua langkah.
    pub dua_langkah: bool,
    #[schema(required = true)]
    pub akun: Option<AkunBayar>,
    /// Percobaan terakhir di akun percobaan.
    #[schema(required = true)]
    pub percobaan: Option<TransaksiOnline>,
    pub selisih: Vec<SelisihBayar>,
}

#[utoipa::path(get, path = "/organisasi/{organisasi}/pembayaran-online", operation_id = "bukaBayarOnline",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 200, body = BayarOnline),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn buka(
    State(app): State<Aplikasi>,
    masuk: Masuk,
    saya: Anggota,
) -> Result<Json<BayarOnline>, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    let akun = ruang.akun_midtrans().await?;
    let percobaan = match &akun {
        Some(a) if a.uji => ruang.percobaan_terakhir(a.id).await?,
        _ => None,
    };
    let selisih = ruang.daftar_selisih().await?;
    Ok(Json(BayarOnline {
        tersedia: app.midtrans.is_some(),
        dua_langkah: masuk.dua_langkah,
        akun: akun.map(|a| AkunBayar {
            uji: a.uji,
            akhiran: a.akhiran,
            disambungkan_oleh: a.pembuat,
            disambungkan_pada: a.dibuat_pada,
            ditolak: a.ditolak,
        }),
        percobaan: percobaan.map(Into::into),
        selisih: selisih
            .into_iter()
            .map(|b| SelisihBayar {
                id: b.id,
                kontrak: b.kontrak_id,
                nama: b.nama,
                nomor: b.nomor,
                nama_properti: b.nama_properti,
                jumlah: b.jumlah,
                jenis: match b.selisih {
                    Selisih::JumlahBeda => JenisSelisih::JumlahBeda,
                    Selisih::TidakAda => JenisSelisih::TidakAda,
                    Selisih::KembaliBeda => JenisSelisih::KembaliBeda,
                },
                jumlah_midtrans: b.jumlah_midtrans,
                dibuat_pada: b.dibuat_pada,
            })
            .collect(),
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct IsianMidtrans {
    /// Server key dari dasbor Midtrans. Disimpan terenkripsi dan tidak pernah
    /// ditampilkan lagi.
    kunci: String,
}

/// Sambungkan akun Midtrans, atau ganti kuncinya. Kuncinya langsung dicoba.
#[utoipa::path(put, path = "/organisasi/{organisasi}/pembayaran-online", operation_id = "sambungkanMidtrans",
    params(("organisasi" = Uuid, Path)), request_body = IsianMidtrans, responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 503, body = IsiGalat),
))]
pub async fn sambungkan(
    State(app): State<Aplikasi>,
    masuk: Masuk,
    saya: Anggota,
    Isi(isian): Isi<IsianMidtrans>,
) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    // Orang yang mencuri sandi tidak boleh membelokkan uang sewa ke akunnya sendiri.
    if !masuk.dua_langkah {
        return Err(Galat::PerluDuaLangkahOwner);
    }
    let m = midtrans(&app)?;
    let kunci = isian.kunci.trim();
    if !(16..=200).contains(&kunci.len()) || !kunci.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Galat::Isian(
            "kunci",
            "Salin server key secara utuh dari dasbor Midtrans.",
        ));
    }
    if kunci.contains("-client-") {
        return Err(Galat::Isian(
            "kunci",
            "Itu client key. Salin yang bernama server key.",
        ));
    }
    let akun = m.kenali(kunci).await.map_err(|e| match e {
        Gagal::KunciDitolak => Galat::Isian("kunci", "Midtrans tidak mengenal server key ini."),
        lain => Galat::Midtrans(lain),
    })?;
    let id = Uuid::now_v7();
    let rapat = m
        .kunci_rapat(kunci, id)
        .map_err(|e| Galat::Midtrans(Gagal::Putus(e)))?;
    let akhiran = kunci.get(kunci.len() - 4..).unwrap_or_default();
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .sambungkan_midtrans(id, akun.uji, &rapat, akhiran)
        .await?;
    let sasaran = if akun.uji { "akun percobaan" } else { "" };
    ruang.catat("midtrans_disambungkan", sasaran).await?;
    ruang.simpan().await?;
    kabari_perubahan(&app, &saya, "Akun Midtrans disambungkan").await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Semua owner dikabari, termasuk pelakunya, supaya perubahan oleh orang lain
/// yang memakai akunnya tetap ketahuan.
async fn kabari_perubahan(app: &Aplikasi, saya: &Anggota, judul: &str) -> Result<(), Galat> {
    let isi = format!(
        "Oleh {}. Bila bukan Anda, ganti kata sandi sekarang.",
        saya.pengguna.nama
    );
    let kabar = buat_kabar(
        Jenis::Pembayaran,
        judul.to_owned(),
        &isi,
        "/pembayaran-online".to_owned(),
    );
    kabari_owner(&app.pool, saya.organisasi, &kabar).await?;
    online::buang_kunci_lama(&app.pool).await?;
    app.kabarkan(saya.organisasi).await;
    Ok(())
}

/// Penghuni tidak bisa membayar online lagi. Yang sudah dibuka tetap tercatat.
#[utoipa::path(delete, path = "/organisasi/{organisasi}/pembayaran-online", operation_id = "lepasMidtrans",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn lepas(State(app): State<Aplikasi>, saya: Anggota) -> Result<StatusCode, Galat> {
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    if ruang.lepas_midtrans().await? {
        ruang.catat("midtrans_dilepas", "").await?;
        ruang.simpan().await?;
        kabari_perubahan(&app, &saya, "Akun Midtrans dilepas").await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

// ── Membayar ────────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct HalamanBayar {
    pub id: Uuid,
    /// Halaman di Midtrans.
    pub alamat: String,
}

#[derive(Serialize, ToSchema)]
pub struct BayarMenunggu {
    pub id: Uuid,
    pub jumlah: i64,
    pub alamat: String,
    #[schema(value_type = String, format = DateTime)]
    pub kedaluwarsa: Timestamp,
}

pub async fn menunggu(
    ruang: &mut Ruang,
    saya: &Anggota,
    kontrak: Uuid,
) -> Result<Vec<BayarMenunggu>, Galat> {
    Ok(ruang
        .transaksi_menunggu(kontrak)
        .await?
        .into_iter()
        .filter(|t| t.dibuat_oleh == saya.pengguna.id)
        .filter_map(|t| {
            Some(BayarMenunggu {
                id: t.id,
                jumlah: t.jumlah,
                alamat: t.alamat?,
                kedaluwarsa: t.kedaluwarsa,
            })
        })
        .collect())
}

#[derive(Deserialize, ToSchema)]
pub struct IsianBayarOnline {
    jumlah: i64,
}

/// Buat halaman bayar di Midtrans. Jumlah yang sama memakai halaman yang masih berlaku.
#[utoipa::path(post, path = "/organisasi/{organisasi}/kontrak/{kontrak}/bayar-online", operation_id = "bayarOnline",
    params(("organisasi" = Uuid, Path), ("kontrak" = Uuid, Path)), request_body = IsianBayarOnline, responses(
    (status = 201, body = HalamanBayar),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
    (status = 503, body = IsiGalat),
))]
pub async fn bayar(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianBayarOnline>,
) -> Result<(StatusCode, Json<HalamanBayar>), Galat> {
    let (_, id) = jalur;
    saya.wajib(&[Peran::Penghuni])?;
    let mut ruang = saya.ruang(&app).await?;
    let (k, b, hari_ini) = kunci_kontrak(&mut ruang, id, saya.lingkup()).await?;
    let m = app.midtrans.as_ref().ok_or(BELUM_TERSEDIA)?;
    let akun = ruang
        .akun_midtrans()
        .await?
        .filter(|a| !a.uji && !a.ditolak)
        .ok_or(BELUM_TERSEDIA)?;
    if !bisa_bayar(&k) {
        return Err(Galat::Bentrok(
            "Kontrak ini tidak menerima pembayaran. Muat ulang halaman.",
        ));
    }
    let (tagihan, bayar) = ruang.buku(id).await?;
    let sisa = posisi(&tagihan, &bayar, hari_ini).sisa;
    if sisa <= 0 {
        return Err(Galat::Bentrok("Tidak ada tagihan yang perlu dibayar."));
    }
    let jumlah = harga_sah("jumlah", isian.jumlah)?;
    if jumlah > sisa {
        return Err(Galat::Isian(
            "jumlah",
            "Melebihi semua tagihan yang belum dibayar.",
        ));
    }
    if jumlah < minimal(sisa) {
        return Err(Galat::Isian("jumlah", "Paling sedikit Rp10.000."));
    }
    let batas = Timestamp::now() + SISA_UMUR_MENIT.minutes();
    let lama = ruang.transaksi_menunggu(id).await?;
    let masih = lama
        .iter()
        .find(|t| t.akun_id == akun.id && t.jumlah == jumlah && t.kedaluwarsa > batas);
    if let Some(t) = masih
        && let Some(alamat) = &t.alamat
    {
        let alamat = alamat.clone();
        return Ok((StatusCode::CREATED, Json(HalamanBayar { id: t.id, alamat })));
    }
    if ruang.transaksi_sehari(Some(id)).await? >= BATAS_SEHARI {
        return Err(Galat::Bentrok(
            "Terlalu banyak halaman bayar hari ini. Coba lagi besok, atau bayar dengan cara lain.",
        ));
    }
    let keterangan = format!("Sewa kos, {}", sebutan(&k.nomor, &b));
    let kembali_ke = format!("/kos/{}/tagihan", saya.organisasi);
    let halaman = siapkan(
        &app,
        &saya,
        ruang,
        m,
        &akun,
        Baru {
            kontrak: Some(id),
            jumlah,
            keterangan: &keterangan,
            kembali_ke: &kembali_ke,
        },
        &lama,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(halaman)))
}

struct Baru<'a> {
    kontrak: Option<Uuid>,
    jumlah: i64,
    keterangan: &'a str,
    kembali_ke: &'a str,
}

/// Catat dulu, baru hubungi Midtrans. Dengan begitu setiap pembayaran yang masuk
/// selalu punya catatan di sini.
async fn siapkan(
    app: &Aplikasi,
    saya: &Anggota,
    mut ruang: Ruang,
    m: &Midtrans,
    akun: &AkunMidtrans,
    baru: Baru<'_>,
    lama: &[Transaksi],
) -> Result<HalamanBayar, Galat> {
    let id = Uuid::new_v4();
    let kini = Timestamp::now();
    let kedaluwarsa = kini + UMUR_JAM.hours();
    ruang
        .buat_transaksi(id, akun.id, baru.kontrak, baru.jumlah, kedaluwarsa)
        .await?;
    ruang.simpan().await?;
    let kunci = buka_kunci(m, akun)?;
    let pesanan = Pesanan {
        id,
        jumlah: baru.jumlah,
        keterangan: baru.keterangan,
        kembali_ke: baru.kembali_ke,
        mulai: kini,
    };
    // Halaman lama ditutup sebisanya, supaya penghuni tidak membayar dua kali. Bila
    // tetap terbayar, keduanya tercatat dan kelebihannya bisa dikembalikan.
    let tutup = async {
        for t in lama.iter().filter(|t| t.akun_id == akun.id).take(3) {
            if let Err(sebab) = m.batalkan(&kunci, t.id).await {
                tracing::info!(transaksi = %t.id, %sebab, "halaman bayar lama tidak ditutup");
            }
        }
    };
    let tutup = tokio::time::timeout(std::time::Duration::from_secs(8), tutup);
    let (hasil, _) = tokio::join!(m.siapkan(&kunci, &pesanan), tutup);
    let mut ruang = saya.ruang(app).await?;
    match hasil {
        Ok(alamat) => {
            ruang.isi_alamat(id, &alamat).await?;
            ruang.simpan().await?;
            Ok(HalamanBayar { id, alamat })
        }
        Err(sebab) => {
            // Alamatnya tidak pernah sampai ke siapa pun, jadi tidak bisa dibayar.
            ruang.atur_transaksi(id, StatusOnline::Gagal).await?;
            ruang.simpan().await?;
            match sebab {
                Gagal::KunciDitolak => {
                    kos_worker::tolak(&app.pool, akun.id)
                        .await
                        .map_err(|e| Galat::Midtrans(Gagal::Putus(e)))?;
                    app.kabarkan(saya.organisasi).await;
                    Err(BELUM_TERSEDIA)
                }
                Gagal::Ditolak(pesan) => {
                    tracing::warn!(organisasi = %saya.organisasi, pesan, "Midtrans menolak pesanan");
                    // Owner yang bisa membereskannya, sekali sehari cukup.
                    let kabar = Kabar {
                        kunci: Some(format!(
                            "midtrans-tolak:{}:{}",
                            akun.id,
                            Zona::Wib.tanggal(kini)
                        )),
                        ..buat_kabar(
                            Jenis::Pembayaran,
                            "Midtrans menolak pembayaran".to_owned(),
                            "Pastikan akun Midtrans Anda sudah aktif dan cara bayarnya sudah dinyalakan.",
                            "/pembayaran-online".to_owned(),
                        )
                    };
                    kabari_owner(&app.pool, saya.organisasi, &kabar).await?;
                    app.kabarkan(saya.organisasi).await;
                    Err(Galat::Bentrok(
                        "Midtrans belum menerima pembayaran untuk kos ini. Pastikan akun Midtrans pemilik kos sudah aktif.",
                    ))
                }
                putus => Err(Galat::Midtrans(putus)),
            }
        }
    }
}

/// Pembayaran percobaan Rp10.000 di akun percobaan. Tidak masuk pembukuan.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pembayaran-online/coba", operation_id = "cobaBayarOnline",
    params(("organisasi" = Uuid, Path)), responses(
    (status = 201, body = HalamanBayar),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 503, body = IsiGalat),
))]
pub async fn coba(
    State(app): State<Aplikasi>,
    saya: Anggota,
) -> Result<(StatusCode, Json<HalamanBayar>), Galat> {
    saya.wajib(OWNER)?;
    let m = midtrans(&app)?;
    let mut ruang = saya.ruang(&app).await?;
    let akun = ruang
        .akun_midtrans()
        .await?
        .filter(|a| a.uji && !a.ditolak)
        .ok_or(Galat::Bentrok(
            "Percobaan hanya untuk akun percobaan (sandbox) Midtrans.",
        ))?;
    if ruang.transaksi_sehari(None).await? >= BATAS_SEHARI {
        return Err(Galat::Bentrok(
            "Sudah terlalu banyak percobaan hari ini. Coba lagi besok.",
        ));
    }
    let kembali_ke = format!("/kos/{}/pembayaran-online", saya.organisasi);
    let baru = Baru {
        kontrak: None,
        jumlah: MINIMAL,
        keterangan: "Percobaan pembayaran online",
        kembali_ke: &kembali_ke,
    };
    let halaman = siapkan(&app, &saya, ruang, m, &akun, baru, &[]).await?;
    Ok((StatusCode::CREATED, Json(halaman)))
}

// ── Hasilnya ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusTransaksi {
    Menunggu,
    Lunas,
    Kedaluwarsa,
    Batal,
    Gagal,
}

#[derive(Serialize, ToSchema)]
pub struct TransaksiOnline {
    pub id: Uuid,
    pub jumlah: i64,
    pub status: StatusTransaksi,
    /// Misalnya QRIS. Kosong sebelum lunas.
    #[schema(required = true)]
    pub cara: Option<String>,
    /// Tidak masuk pembukuan.
    pub percobaan: bool,
}

impl From<Transaksi> for TransaksiOnline {
    fn from(t: Transaksi) -> Self {
        Self {
            id: t.id,
            jumlah: t.jumlah,
            status: match t.status {
                StatusOnline::Menunggu => StatusTransaksi::Menunggu,
                StatusOnline::Lunas => StatusTransaksi::Lunas,
                StatusOnline::Kedaluwarsa => StatusTransaksi::Kedaluwarsa,
                StatusOnline::Batal => StatusTransaksi::Batal,
                StatusOnline::Gagal => StatusTransaksi::Gagal,
            },
            cara: t.cara,
            percobaan: t.kontrak_id.is_none(),
        }
    }
}

/// Transaksi yang boleh dilihat pelaku.
async fn terlihat(ruang: &mut Ruang, saya: &Anggota, id: Uuid) -> Result<Transaksi, Galat> {
    let t = ruang
        .satu_transaksi(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if saya.peran != Peran::Owner {
        let kontrak = t.kontrak_id.ok_or(Galat::TidakDitemukan)?;
        ruang
            .satu_kontrak(kontrak, saya.lingkup())
            .await?
            .ok_or(Galat::TidakDitemukan)?;
    }
    Ok(t)
}

/// Tanyakan hasilnya ke Midtrans sekarang, tanpa menunggu kabar darinya.
#[utoipa::path(post, path = "/organisasi/{organisasi}/transaksi-online/{transaksi}/periksa", operation_id = "periksaTransaksi",
    params(("organisasi" = Uuid, Path), ("transaksi" = Uuid, Path)), responses(
    (status = 200, body = TransaksiOnline),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 503, body = IsiGalat),
))]
pub async fn periksa(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<Json<TransaksiOnline>, Galat> {
    let (_, id) = jalur;
    saya.wajib(&[Peran::Owner, Peran::Penghuni])?;
    let m = midtrans(&app)?;
    let mut ruang = saya.ruang(&app).await?;
    let t = terlihat(&mut ruang, &saya, id).await?;
    // Transaksinya ditutup dulu, karena pencocokan memakai kunci yang sama.
    drop(ruang);
    let baru_saja = t.diperiksa_detik.is_some_and(|d| d < 3);
    if t.status == StatusOnline::Lunas || baru_saja {
        return Ok(Json(t.into()));
    }
    match kos_worker::periksa(&app.pool, m, id, Timestamp::now()).await {
        Ok(true) => app.kabarkan(saya.organisasi).await,
        Ok(false) => {}
        Err(Gagal::KunciDitolak) => {
            app.kabarkan(saya.organisasi).await;
            return Err(Galat::Bentrok(
                "Midtrans menolak kunci pemilik kos, jadi hasilnya belum bisa dipastikan. Pemilik kos sudah dikabari.",
            ));
        }
        Err(sebab) => return Err(Galat::Midtrans(sebab)),
    }
    let mut ruang = saya.ruang(&app).await?;
    let t = terlihat(&mut ruang, &saya, id).await?;
    Ok(Json(t.into()))
}

/// Kabar dari Midtrans. Isinya hanya dipakai untuk mengetahui transaksi mana yang
/// berubah. Midtrans mengulang kabarnya bila jawabannya bukan 2xx.
pub async fn kabar(
    State(app): State<Aplikasi>,
    isi: axum::body::Bytes,
) -> Result<StatusCode, Galat> {
    let m = app.midtrans.as_ref().ok_or(Galat::TidakDitemukan)?;
    let isi: Value = serde_json::from_slice(&isi).map_err(|_| Galat::PermintaanRusak)?;
    let id: Uuid = isi["order_id"]
        .as_str()
        .and_then(|t| t.parse().ok())
        .ok_or(Galat::TidakDitemukan)?;
    let Some((organisasi, _)) = online::letak_transaksi(&app.pool, id).await? else {
        return Err(Galat::TidakDitemukan);
    };
    let kunci = kos_worker::buka_kunci(&app.pool, m, id)
        .await
        .map_err(|e| Galat::Midtrans(Gagal::Putus(e)))?;
    if !kunci.iter().any(|(_, _, a)| Midtrans::tanda_sah(a, &isi)) {
        tracing::warn!(transaksi = %id, "kabar Midtrans dengan tanda tangan yang salah");
        return Err(Galat::TidakDitemukan);
    }
    if kos_worker::periksa(&app.pool, m, id, Timestamp::now())
        .await
        .map_err(Galat::Midtrans)?
    {
        app.kabarkan(organisasi).await;
    }
    Ok(StatusCode::OK)
}

/// Owner sudah membereskan selisihnya di luar Tom Kos.
#[utoipa::path(post, path = "/organisasi/{organisasi}/transaksi-online/{transaksi}/beres", operation_id = "bereskanSelisih",
    params(("organisasi" = Uuid, Path), ("transaksi" = Uuid, Path)), responses(
    (status = 204),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
))]
pub async fn bereskan(
    State(app): State<Aplikasi>,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
) -> Result<StatusCode, Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let mut ruang = saya.ruang(&app).await?;
    ruang
        .satu_transaksi(id)
        .await?
        .ok_or(Galat::TidakDitemukan)?;
    if ruang.bereskan_selisih(id).await? {
        ruang.catat("selisih_dibereskan", "").await?;
        ruang.simpan().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

// ── Mengembalikan uang ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LewatKembali {
    /// Midtrans mengirim uangnya ke pembayar. Hanya untuk QRIS dan dompet digital.
    Midtrans,
    /// Owner sudah menyerahkan atau mentransfer uangnya sendiri.
    Manual,
}

#[derive(Deserialize, ToSchema)]
pub struct IsianKembali {
    /// Dibuat sekali untuk setiap formulir, supaya uangnya tidak dikembalikan dua kali.
    kunci: Uuid,
    jumlah: i64,
    /// Tanggal uangnya diserahkan. Diabaikan bila lewat Midtrans.
    #[schema(value_type = String, format = Date)]
    tanggal: Date,
    lewat: LewatKembali,
    /// Terlihat oleh penghuni.
    alasan: String,
}

/// Kembalikan sebagian atau seluruh uang dari pembayaran yang sah.
#[utoipa::path(post, path = "/organisasi/{organisasi}/pembayaran/{pembayaran}/kembalikan", operation_id = "kembalikanUang",
    params(("organisasi" = Uuid, Path), ("pembayaran" = Uuid, Path)), request_body = IsianKembali, responses(
    (status = 201, body = Dibuat, description = "Lewat Midtrans, hasilnya bisa masih diproses"),
    (status = 401, body = IsiGalat),
    (status = 403, body = IsiGalat),
    (status = 404, body = IsiGalat),
    (status = 409, body = IsiGalat),
    (status = 422, body = IsiGalat),
))]
pub async fn kembalikan(
    State(app): State<Aplikasi>,
    masuk: Masuk,
    saya: Anggota,
    Jalur(jalur): Jalur<(Uuid, Uuid)>,
    Isi(isian): Isi<IsianKembali>,
) -> Result<(StatusCode, Json<Dibuat>), Galat> {
    let (_, id) = jalur;
    saya.wajib(OWNER)?;
    let otomatis = isian.lewat == LewatKembali::Midtrans;
    let akun = if otomatis && masuk.dua_langkah {
        akun_pembayaran(&app, &saya, id).await?
    } else {
        None
    };
    let mut ruang = saya.ruang(&app).await?;
    let (p, kamar, hari_ini) = kunci_pembayaran(&mut ruang, id, Lingkup::Semua).await?;
    let kunci = isian.kunci.to_string();
    let ada = ruang.pengembalian(&[id]).await?;
    if let Some(k) = ada.iter().find(|k| k.kunci == kunci) {
        return if (k.jumlah, k.midtrans) == (isian.jumlah, otomatis) {
            Ok((StatusCode::CREATED, Json(Dibuat { id: k.id })))
        } else {
            Err(Galat::Bentrok(
                "Pengembalian ini sudah tercatat. Muat ulang halaman untuk melihatnya.",
            ))
        };
    }
    match p.status {
        StatusPembayaran::Sah => {}
        StatusPembayaran::Menunggu => {
            return Err(Galat::Bentrok(
                "Pembayaran ini belum disahkan, jadi belum ada yang dikembalikan.",
            ));
        }
        StatusPembayaran::Ditolak | StatusPembayaran::Batal => return Err(SUDAH_DIPUTUS),
    }
    if p.metode == Metode::Jaminan {
        return Err(Galat::Bentrok(
            "Uang jaminan dikembalikan lewat proses keluar.",
        ));
    }
    let jumlah = harga_sah("jumlah", isian.jumlah)?;
    if jumlah == 0 {
        return Err(Galat::Isian("jumlah", "Isi jumlah yang dikembalikan."));
    }
    if jumlah > p.jumlah - p.dikembalikan {
        return Err(Galat::Isian(
            "jumlah",
            "Melebihi uang yang diterima dari pembayaran ini.",
        ));
    }
    let alasan = keterangan_sah("alasan", &isian.alasan, 200)?;
    let tanggal = if otomatis {
        hari_ini
    } else {
        dalam_rentang("tanggal", isian.tanggal, p.tanggal, hari_ini)?
    };
    let akun = if otomatis {
        if !masuk.dua_langkah {
            return Err(Galat::PerluDuaLangkahOwner);
        }
        if !p.bisa_kembali {
            return Err(Galat::Isian(
                "lewat",
                "Midtrans tidak bisa mengembalikan pembayaran ini. Transfer sendiri, lalu catat di sini.",
            ));
        }
        let m = midtrans(&app)?;
        let akun = akun.ok_or(Galat::Bentrok(
            "Akun Midtrans pembayaran ini sudah dilepas. Transfer sendiri, lalu catat di sini.",
        ))?;
        Some((m, akun))
    } else {
        None
    };
    let isi = IsiKembali {
        kunci: &kunci,
        jumlah,
        tanggal,
        midtrans: otomatis,
        status: if otomatis {
            StatusKembali::Diproses
        } else {
            StatusKembali::Selesai
        },
        alasan: &alasan,
        oleh: Some(saya.pengguna.id),
    };
    let kembali = ruang.catat_pengembalian(id, &isi).await?;
    // Tagihan mendatang yang terbit karena uang ini ikut disusun ulang.
    ruang
        .susun_ulang(p.kontrak_id, hari_ini, |t| t.dari > hari_ini)
        .await?;
    ruang.catat("uang_dikembalikan", &kamar).await?;
    if !otomatis {
        let judul = format!("Uang dikembalikan: {kamar}");
        kabari_bayar(&mut ruang, p.kontrak_id, None, judul).await?;
    }
    ruang.simpan().await?;
    if let Some((m, akun)) = akun {
        kirim_kembali(&app, &saya, m, &akun, &p.kunci, &isi, kembali, id, &kamar).await?;
    }
    app.kabarkan(saya.organisasi).await;
    Ok((StatusCode::CREATED, Json(Dibuat { id: kembali })))
}

/// Kunci Midtrans yang menerima pembayaran ini. Dibaca sebelum transaksi utamanya
/// dibuka, supaya satu permintaan tidak pernah memegang dua koneksi sekaligus.
async fn akun_pembayaran(
    app: &Aplikasi,
    saya: &Anggota,
    pembayaran: Uuid,
) -> Result<Option<Akun>, Galat> {
    let Some(m) = &app.midtrans else {
        return Ok(None);
    };
    let mut ruang = saya.ruang(app).await?;
    let (p, ..) = kunci_pembayaran(&mut ruang, pembayaran, Lingkup::Semua).await?;
    drop(ruang);
    if p.metode != Metode::Online {
        return Ok(None);
    }
    // ID transaksinya sama dengan kunci pembayarannya.
    let kunci = kos_worker::buka_kunci(&app.pool, m, p.kunci)
        .await
        .map_err(|e| Galat::Midtrans(Gagal::Putus(e)))?;
    Ok(kunci.into_iter().next().map(|(_, _, akun)| akun))
}

/// Uangnya sudah dipesan di catatan kita, jadi tidak bisa dikembalikan dua kali.
/// Bila jawabannya tidak sampai, statusnya tetap diproses sampai dicocokkan.
#[expect(clippy::too_many_arguments, reason = "hanya dipanggil di satu tempat")]
async fn kirim_kembali(
    app: &Aplikasi,
    saya: &Anggota,
    m: &Midtrans,
    akun: &Akun,
    transaksi: &Uuid,
    isi: &IsiKembali<'_>,
    kembali: Uuid,
    pembayaran: Uuid,
    kamar: &str,
) -> Result<(), Galat> {
    let hasil = m
        .kembalikan(akun, *transaksi, isi.kunci, isi.jumlah, isi.alasan)
        .await;
    if let Err(Gagal::Putus(sebab)) = &hasil {
        tracing::warn!(%transaksi, sebab = format!("{sebab:#}"), "pengembalian belum pasti");
        return Ok(());
    }
    let mut ruang = saya.ruang(app).await?;
    let (p, _, hari_ini) = kunci_pembayaran(&mut ruang, pembayaran, Lingkup::Semua).await?;
    let berhasil = hasil.is_ok();
    // Kabar dari Midtrans bisa lebih dulu sampai dan menyelesaikannya.
    let masih = ruang
        .pengembalian(&[pembayaran])
        .await?
        .iter()
        .any(|k| k.id == kembali && k.status == StatusKembali::Diproses);
    if masih {
        let status = if berhasil {
            StatusKembali::Selesai
        } else {
            StatusKembali::Gagal
        };
        ruang
            .atur_pengembalian(kembali, status, isi.tanggal)
            .await?;
        ruang.terbitkan(p.kontrak_id, hari_ini).await?;
    }
    if berhasil {
        let judul = format!("Uang dikembalikan: {kamar}");
        kabari_bayar(&mut ruang, p.kontrak_id, None, judul).await?;
    }
    ruang.simpan().await?;
    match hasil {
        Ok(()) => Ok(()),
        Err(sebab) => {
            tracing::warn!(%transaksi, %sebab, "Midtrans menolak pengembalian");
            Err(Galat::Bentrok(
                "Midtrans menolak pengembaliannya, dan uangnya tidak berkurang. Periksa saldo dan izin pengembalian di dasbor Midtrans, atau transfer sendiri.",
            ))
        }
    }
}
