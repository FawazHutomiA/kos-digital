//! Mencocokkan pembayaran online dengan catatan Midtrans.
//!
//! Semua jalan masuk (kabar dari Midtrans, halaman yang dibuka penghuni setelah
//! membayar, dan jadwal) berakhir di [`periksa`]. Isinya selalu ditanyakan balik
//! ke Midtrans, jadi kabar palsu, ganda, atau terlambat tidak mengubah apa pun.

use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use futures_util::{StreamExt, stream};
use jiff::{SignedDuration, Timestamp, civil::Date};
use kos_bayar::{Akun, Gagal, Keadaan, Lunas, Midtrans};
use kos_db::{
    kontrak::Lingkup,
    kos::ZonaDb,
    notifikasi::{Jenis, Kabar, Penerima, kabari_owner},
    online::{self, IsiKembali, Selisih, StatusKembali, StatusOnline, Transaksi},
    ruang::Ruang,
    tagihan::{IsiPembayaran, Metode},
};
use kos_domain::kos::Zona;
use sqlx::PgPool;
use uuid::Uuid;

/// Permintaan ke Midtrans yang berjalan bersamaan.
const SEKALIGUS: usize = 5;
/// Jeda setelah halaman bayarnya berakhir, supaya uang yang masuk di detik
/// terakhir tidak terlewat.
const TENGGANG: SignedDuration = SignedDuration::from_hours(1);
/// Pengembalian yang tidak muncul di Midtrans selama ini dianggap gagal.
const TUNGGU_KEMBALI: SignedDuration = SignedDuration::from_hours(24);

/// Benar bila ada yang berubah, jadi ada kabar untuk dikirim.
pub async fn periksa(
    pool: &PgPool,
    midtrans: &Midtrans,
    id: Uuid,
    kini: Timestamp,
) -> Result<bool, Gagal> {
    let Some((organisasi, properti)) = online::letak_transaksi(pool, id).await.context("letak")?
    else {
        return Ok(false);
    };
    let keadaan = tanya(pool, midtrans, id).await?;
    terapkan(pool, organisasi, properti, id, &keadaan, kini)
        .await
        .map_err(Gagal::Putus)
}

/// Kunci yang bisa dipakai untuk transaksi ini, yang membuatnya lebih dulu.
pub async fn buka_kunci(
    pool: &PgPool,
    midtrans: &Midtrans,
    id: Uuid,
) -> anyhow::Result<Vec<(Uuid, bool, Akun)>> {
    online::kunci_akun(pool, id)
        .await?
        .into_iter()
        .map(|k| {
            let akun = midtrans.buka(&k.kunci, k.akun_id, k.uji)?;
            Ok((k.akun_id, k.asli, akun))
        })
        .collect()
}

async fn tanya(pool: &PgPool, midtrans: &Midtrans, id: Uuid) -> Result<Keadaan, Gagal> {
    for (akun_id, asli, akun) in buka_kunci(pool, midtrans, id).await? {
        match midtrans.keadaan(&akun, id).await {
            // Akun penggantinya bisa milik usaha lain, yang memang tidak mengenal pesanan ini.
            Ok(Keadaan::BelumAda) if !asli => {}
            Err(Gagal::KunciDitolak) => tolak(pool, akun_id).await?,
            hasil => return hasil,
        }
    }
    Err(Gagal::KunciDitolak)
}

/// Catat bahwa kuncinya ditolak, dan kabari owner sekali saja.
pub async fn tolak(pool: &PgPool, akun: Uuid) -> anyhow::Result<()> {
    if let Some(organisasi) = online::tolak_akun(pool, akun).await? {
        let kabar = Kabar {
            jenis: Jenis::Pembayaran,
            judul: "Pembayaran online berhenti".into(),
            isi: "Midtrans menolak kuncinya. Sambungkan lagi dengan server key yang baru.".into(),
            tujuan: "/pembayaran-online".into(),
            kunci: Some(format!("midtrans:{akun}")),
            pengumuman: None,
        };
        kabari_owner(pool, organisasi, &kabar).await?;
    }
    Ok(())
}

async fn terapkan(
    pool: &PgPool,
    organisasi: Uuid,
    properti: Option<Uuid>,
    id: Uuid,
    keadaan: &Keadaan,
    kini: Timestamp,
) -> anyhow::Result<bool> {
    let mut ruang = Ruang::mulai(pool, organisasi, Uuid::nil()).await?;
    let zona = match properti {
        Some(p) => {
            let b = ruang
                .kunci_bangunan(p)
                .await?
                .context("propertinya tidak ada")?;
            let ZonaDb(zona) = b.zona_waktu;
            zona
        }
        None => Zona::Wib,
    };
    let Some(t) = ruang.kunci_transaksi(id).await? else {
        return Ok(false);
    };
    let berubah = match keadaan {
        Keadaan::Lunas(l) => lunas(&mut ruang, &t, l, zona, kini).await?,
        _ if t.status == StatusOnline::Lunas => {
            ruang.atur_transaksi(id, StatusOnline::Lunas).await?;
            t.kontrak_id.is_some() && beda(&mut ruang, id, Selisih::TidakAda, None).await?
        }
        lain => {
            let habis = |tenggang| kini > t.kedaluwarsa.saturating_add(tenggang).unwrap_or(kini);
            let status = match lain {
                Keadaan::Kedaluwarsa => StatusOnline::Kedaluwarsa,
                Keadaan::Batal => StatusOnline::Batal,
                // Ditolak sekali belum berarti selesai, karena penghuni bisa mencoba
                // cara lain di halaman yang sama.
                Keadaan::Gagal if habis(TENGGANG) => StatusOnline::Gagal,
                Keadaan::BelumAda if habis(TENGGANG) => StatusOnline::Kedaluwarsa,
                Keadaan::Menunggu if habis(TUNGGU_KEMBALI) => StatusOnline::Kedaluwarsa,
                _ => t.status,
            };
            ruang.atur_transaksi(id, status).await?;
            false
        }
    };
    ruang.simpan().await?;
    Ok(berubah)
}

/// Tandai untuk diperiksa owner. Kabarnya hanya sekali untuk satu jenis selisih.
async fn beda(
    ruang: &mut Ruang,
    id: Uuid,
    selisih: Selisih,
    jumlah: Option<i64>,
) -> anyhow::Result<bool> {
    let baru = ruang.tandai_selisih(id, Some(selisih), jumlah).await?;
    if baru {
        let kabar = Kabar {
            jenis: Jenis::Pembayaran,
            judul: "Pembayaran online perlu diperiksa".into(),
            isi: "Catatan Tom Kos dan Midtrans tidak sama.".into(),
            tujuan: "/pembayaran-online".into(),
            kunci: Some(format!("selisih:{id}:{}", selisih.teks())),
            pengumuman: None,
        };
        ruang.kabari(Penerima::Owner, &kabar).await?;
    }
    Ok(baru)
}

async fn lunas(
    ruang: &mut Ruang,
    t: &Transaksi,
    l: &Lunas,
    zona: Zona,
    kini: Timestamp,
) -> anyhow::Result<bool> {
    let hari_ini = zona.tanggal(kini);
    if l.jumlah != t.jumlah {
        // Tidak dicatat sendiri, karena jumlahnya bukan yang diminta.
        if t.status != StatusOnline::Lunas {
            ruang.atur_transaksi(t.id, StatusOnline::Gagal).await?;
        }
        return if t.kontrak_id.is_some() {
            beda(ruang, t.id, Selisih::JumlahBeda, Some(l.jumlah)).await
        } else {
            Ok(false)
        };
    }
    let mut berubah = false;
    let mut pembayaran = t.pembayaran_id;
    if t.status != StatusOnline::Lunas {
        let waktu = l.waktu.unwrap_or(kini).min(kini);
        if let Some(kontrak) = t.kontrak_id {
            pembayaran = Some(catat(ruang, t, kontrak, zona.tanggal(waktu), hari_ini).await?);
        }
        ruang
            .lunasi_transaksi(t.id, pembayaran, waktu, &l.cara, l.bisa_kembali)
            .await?;
        berubah = true;
    } else {
        ruang.atur_transaksi(t.id, StatusOnline::Lunas).await?;
    }
    let (Some(kontrak), Some(pembayaran)) = (t.kontrak_id, pembayaran) else {
        return Ok(berubah);
    };
    let k = kembali(ruang, t, l, pembayaran, zona, kini).await?;
    if k.berubah {
        ruang
            .susun_ulang(kontrak, hari_ini, |t| t.dari > hari_ini)
            .await?;
    }
    if k.beda {
        let jumlah = l.kembali.iter().map(|k| k.jumlah).sum();
        berubah |= beda(ruang, t.id, Selisih::KembaliBeda, Some(jumlah)).await?;
    } else {
        ruang.tandai_selisih(t.id, None, None).await?;
    }
    Ok(berubah || k.berubah)
}

/// Uangnya sudah masuk ke akun owner, jadi langsung sah.
async fn catat(
    ruang: &mut Ruang,
    t: &Transaksi,
    kontrak: Uuid,
    tanggal: Date,
    hari_ini: Date,
) -> anyhow::Result<Uuid> {
    let k = ruang
        .satu_kontrak(kontrak, Lingkup::Semua)
        .await?
        .context("kontraknya tidak ada")?;
    let kabar = |judul: String| Kabar {
        jenis: Jenis::Pembayaran,
        judul,
        isi: "Buka untuk melihat rinciannya.".into(),
        tujuan: format!("/penghuni/{kontrak}"),
        kunci: Some(format!("online:{}", t.id)),
        pengumuman: None,
    };
    let kamar = &k.nomor;
    ruang
        .kabari(
            Penerima::Kontrak(kontrak),
            &kabar(format!("Pembayaran diterima: kamar {kamar}")),
        )
        .await?;
    ruang
        .kabari(
            Penerima::Owner,
            &kabar(format!("Pembayaran online masuk: kamar {kamar}")),
        )
        .await?;
    // Pembayaran dan riwayatnya atas nama penghuni yang membayar.
    ruang.atas_nama(t.dibuat_oleh);
    let isi = IsiPembayaran {
        kunci: t.id,
        jumlah: t.jumlah,
        tanggal,
        metode: Metode::Online,
        berkas: None,
    };
    let id = ruang.catat_pembayaran(kontrak, isi, true).await?;
    ruang
        .catat("pembayaran_online", &format!("kamar {kamar}"))
        .await?;
    ruang.atas_nama(Uuid::nil());
    ruang.terbitkan(kontrak, hari_ini).await?;
    Ok(id)
}

#[derive(Default)]
struct HasilKembali {
    berubah: bool,
    beda: bool,
}

/// Samakan pengembalian kita dengan catatan Midtrans.
async fn kembali(
    ruang: &mut Ruang,
    t: &Transaksi,
    l: &Lunas,
    pembayaran: Uuid,
    zona: Zona,
    kini: Timestamp,
) -> anyhow::Result<HasilKembali> {
    let kita = ruang.pengembalian(&[pembayaran]).await?;
    let mut hasil = HasilKembali::default();
    let mut total: i64 = kita
        .iter()
        .filter(|k| k.status != StatusKembali::Gagal)
        .map(|k| k.jumlah)
        .sum();
    for r in &l.kembali {
        let tanggal = zona.tanggal(r.waktu.unwrap_or(kini).min(kini));
        match kita.iter().find(|k| k.midtrans && k.kunci == r.kunci) {
            Some(k) if k.jumlah != r.jumlah => hasil.beda = true,
            Some(k) if k.status == StatusKembali::Selesai => {}
            Some(k) => {
                if k.status == StatusKembali::Gagal {
                    if total + k.jumlah > t.jumlah {
                        hasil.beda = true;
                        continue;
                    }
                    total += k.jumlah;
                }
                ruang
                    .atur_pengembalian(k.id, StatusKembali::Selesai, tanggal)
                    .await?;
                hasil.berubah = true;
            }
            None if r.jumlah > 0 && total + r.jumlah <= t.jumlah => {
                let isi = IsiKembali {
                    kunci: &r.kunci,
                    jumlah: r.jumlah,
                    tanggal,
                    midtrans: true,
                    status: StatusKembali::Selesai,
                    alasan: "Dikembalikan dari dasbor Midtrans",
                    oleh: None,
                };
                ruang.catat_pengembalian(pembayaran, &isi).await?;
                total += r.jumlah;
                hasil.berubah = true;
            }
            None => hasil.beda = true,
        }
    }
    for k in kita.iter().filter(|k| k.midtrans) {
        let lama = kini.duration_since(k.dibuat_pada) > TUNGGU_KEMBALI;
        if !lama || l.kembali.iter().any(|r| r.kunci == k.kunci) {
            continue;
        }
        match k.status {
            StatusKembali::Diproses => {
                ruang
                    .atur_pengembalian(k.id, StatusKembali::Gagal, k.tanggal)
                    .await?;
                hasil.berubah = true;
            }
            StatusKembali::Selesai => hasil.beda = true,
            StatusKembali::Gagal => {}
        }
    }
    Ok(hasil)
}

/// Periksa semuanya, dan lanjut walaupun ada yang gagal. Kunci yang ditolak
/// sudah dikabarkan kepada owner, jadi bukan kegagalan di sini.
async fn periksa_semua(pool: &PgPool, midtrans: &Midtrans, semua: Vec<Uuid>) -> anyhow::Result<()> {
    let jumlah = semua.len();
    let kini = Timestamp::now();
    let gagal = stream::iter(semua)
        .map(|id| async move {
            match periksa(pool, midtrans, id, kini).await {
                Ok(_) | Err(Gagal::KunciDitolak) => 0,
                Err(sebab) => {
                    tracing::warn!(transaksi = %id, sebab = format!("{sebab:#}"), "belum dicocokkan");
                    1
                }
            }
        })
        .buffer_unordered(SEKALIGUS)
        .fold(0, |n, satu| async move { n + satu })
        .await;
    if gagal > 0 {
        bail!("{gagal} dari {jumlah} pembayaran online belum dicocokkan");
    }
    Ok(())
}

/// Setiap jam: yang masih menunggu, untuk kabar Midtrans yang tidak sampai.
pub async fn periksa_tertunda(pool: &PgPool, midtrans: &Midtrans) -> anyhow::Result<()> {
    let semua = online::transaksi_tertunda(pool, 100).await?;
    tokio::time::timeout(
        Duration::from_secs(20),
        periksa_semua(pool, midtrans, semua),
    )
    .await
    .map_err(|_| anyhow!("waktu mencocokkan pembayaran online habis"))?
}

/// Setiap hari: semua transaksi satu organisasi yang masih bisa berubah.
pub async fn cocokkan(pool: &PgPool, midtrans: &Midtrans, organisasi: Uuid) -> anyhow::Result<()> {
    let semua = online::transaksi_dicocokkan(pool, organisasi).await?;
    let jumlah = semua.len();
    periksa_semua(pool, midtrans, semua).await?;
    tracing::info!(%organisasi, jumlah, "pembayaran online dicocokkan");
    Ok(())
}
