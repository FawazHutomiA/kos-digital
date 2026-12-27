//! Pekerjaan latar belakang. Antrean disimpan di PostgreSQL lewat Apalis,
//! dalam skema `apalis` yang terpisah dari tabel aplikasi.
//!
//! Tidak ada proses yang menyala terus. API memanggil [`harian`] saat jadwal
//! tiba, lalu antrean dikerjakan sampai habis.

mod cadangan;
mod kabar;
mod online;

use std::{sync::Arc, time::Duration};

use anyhow::bail;
use apalis::prelude::*;
use apalis_postgres::PostgresStorage;
use jiff::Timestamp;
use kos_bayar::Midtrans;
use kos_berkas::Gudang;
use kos_db::{akun, antrean, berkas, langganan, layanan, notifikasi, penutupan, tagihan};
use kos_domain::kos::Zona;
use kos_kabar::Pengirim;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

pub use cadangan::{cadangkan, letak_cadangan, pulihkan};
pub use kabar::{coba_push, kirim, kunci_push};
pub use online::{buka_kunci, cocokkan, periksa, tolak};

/// Di bawah batas waktu fungsi Vercel. Sisa pekerjaan tetap aman di antrean.
const BATAS_KERJA: Duration = Duration::from_secs(50);

/// Yang dibutuhkan pekerjaan di belakang layar.
#[derive(Clone)]
pub struct Lingkungan {
    pub pool: PgPool,
    pub gudang: Gudang,
    pub pengirim: Pengirim,
    /// Kosong bila pembayaran online belum disiapkan.
    pub midtrans: Option<Midtrans>,
    /// Alamat database untuk pencadangan. Kosong berarti tidak dicadangkan.
    pub database: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pekerjaan {
    /// Membuktikan antrean berfungsi. Dikirim setiap jadwal harian.
    PeriksaAntrean,
    /// Satu properti satu pekerjaan, jadi kegagalan di satu pelanggan tidak
    /// menghentikan yang lain.
    TerbitkanTagihan {
        organisasi: Uuid,
        properti: Uuid,
    },
    BersihkanBerkas,
    /// Bandingkan catatan satu kos dengan Midtrans.
    CocokkanPembayaran {
        organisasi: Uuid,
    },
    /// Kos yang sudah ditutup owner-nya.
    HapusKos {
        organisasi: Uuid,
    },
    Cadangkan,
}

pub async fn kerjakan(tugas: Pekerjaan, l: Data<Lingkungan>) -> Result<(), BoxDynError> {
    let kini = Timestamp::now();
    match tugas {
        Pekerjaan::PeriksaAntrean => {
            layanan::catat_detak(&l.pool, layanan::ANTREAN, kini).await?;
            tracing::info!("antrean berfungsi");
        }
        Pekerjaan::TerbitkanTagihan {
            organisasi,
            properti,
        } => {
            let terbit = tagihan::terbitkan_properti(&l.pool, organisasi, properti, kini).await?;
            tracing::info!(%properti, terbit, "tagihan diterbitkan");
        }
        Pekerjaan::BersihkanBerkas => {
            let (id, letak): (Vec<_>, Vec<_>) =
                berkas::berkas_lepas(&l.pool).await?.into_iter().unzip();
            l.gudang.hapus(&letak).await?;
            berkas::hapus_catatan_berkas(&l.pool, &id).await?;
        }
        Pekerjaan::CocokkanPembayaran { organisasi } => {
            if let Some(m) = &l.midtrans {
                cocokkan(&l.pool, m, organisasi).await?;
            }
        }
        Pekerjaan::HapusKos { organisasi } => {
            let hari_ini = Zona::Wib.tanggal(kini);
            if let Some(p) = penutupan::hapus(&l.pool, organisasi, hari_ini).await? {
                l.gudang.hapus(&p.berkas).await?;
                p.selesai().await?;
                tracing::info!(%organisasi, "kos yang ditutup sudah dihapus");
            }
        }
        Pekerjaan::Cadangkan => cadangkan(&l, kini).await?,
    }
    Ok(())
}

/// Membuat tabel antrean. Hanya dipanggil oleh perintah migrasi dan uji.
pub async fn siapkan_antrean(pool: &PgPool) -> anyhow::Result<PostgresStorage<Pekerjaan>> {
    PostgresStorage::setup(pool).await?;
    Ok(PostgresStorage::new(pool))
}

/// Pekerjaan sekali sehari. Detak hanya dicatat bila antrean benar-benar habis,
/// sehingga halaman status menunjukkan jadwal yang gagal.
pub async fn harian(l: &Lingkungan) -> anyhow::Result<()> {
    let pool = &l.pool;
    akun::bersihkan(pool).await?;
    notifikasi::bersihkan(pool).await?;
    let hari_ini = Zona::Wib.tanggal(Timestamp::now());
    langganan::harian(pool, hari_ini).await?;
    penutupan::ingatkan(pool, hari_ini).await?;
    let mut penyimpanan = PostgresStorage::new(pool);
    penyimpanan.push(Pekerjaan::PeriksaAntrean).await?;
    for organisasi in penutupan::jatuh_tempo(pool, hari_ini).await? {
        penyimpanan.push(Pekerjaan::HapusKos { organisasi }).await?;
    }
    if l.midtrans.is_some() {
        kos_db::online::buang_kunci_lama(pool).await?;
        for organisasi in kos_db::online::organisasi_dicocokkan(pool).await? {
            penyimpanan
                .push(Pekerjaan::CocokkanPembayaran { organisasi })
                .await?;
        }
    }
    for (organisasi, properti) in tagihan::properti_ditagih(pool).await? {
        let tugas = Pekerjaan::TerbitkanTagihan {
            organisasi,
            properti,
        };
        penyimpanan.push(tugas).await?;
    }
    if l.gudang.aktif() {
        penyimpanan.push(Pekerjaan::BersihkanBerkas).await?;
        if l.database.is_some() {
            penyimpanan.push(Pekerjaan::Cadangkan).await?;
        }
    }

    let nama = format!("harian-{}", Timestamp::now().as_nanosecond());
    WorkerBuilder::new(nama)
        .backend(penyimpanan)
        .data(l.clone())
        .build(kerjakan)
        .run_until(sampai_habis(pool.clone()))
        .await?;

    let tersisa = antrean::tersisa(pool).await?;
    if tersisa > 0 {
        bail!("{tersisa} pekerjaan belum selesai");
    }
    layanan::catat_detak(pool, layanan::JADWAL_HARIAN, Timestamp::now()).await?;
    Ok(())
}

/// Dipanggil setiap jam di siang hari: taruh pengingat yang sudah waktunya, lalu
/// kirim semua kabar yang tertunda. Aman dipanggil dua kali.
pub async fn ingatkan(l: &Lingkungan, kini: Timestamp) -> anyhow::Result<()> {
    let pool = &l.pool;
    let mut gagal = 0;
    for (organisasi, properti) in notifikasi::properti_diingatkan(pool).await? {
        // Kegagalan di satu pelanggan tidak menghentikan yang lain.
        match notifikasi::ingatkan_properti(pool, organisasi, properti, kini).await {
            Ok(masuk) if masuk > 0 => tracing::info!(%properti, masuk, "pengingat dibuat"),
            Ok(_) => {}
            Err(sebab) => {
                gagal += 1;
                tracing::error!(%properti, %sebab, "pengingat gagal dibuat");
            }
        }
    }
    // Kegagalan di Midtrans tidak menahan kabar yang lain.
    // Yang terlewat dicoba lagi sejam kemudian, dan jadwal harian lebih ketat.
    if let Some(m) = &l.midtrans
        && let Err(e) = online::periksa_tertunda(pool, m).await
    {
        tracing::error!(
            sebab = format!("{e:#}"),
            "pembayaran online belum dicocokkan"
        );
    }
    kirim(pool, &l.pengirim, None, Duration::from_secs(30)).await?;
    if gagal > 0 {
        bail!("pengingat gagal di {gagal} properti");
    }
    layanan::catat_detak(pool, layanan::PENGINGAT, kini).await?;
    Ok(())
}

async fn sampai_habis(pool: PgPool) -> std::io::Result<()> {
    let tunggu = async {
        while !matches!(antrean::tersisa(&pool).await, Ok(0)) {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    };
    // Waktu habis bukan kegagalan di sini. Pemanggil yang memeriksa sisanya.
    tokio::time::timeout(BATAS_KERJA, tunggu).await.ok();
    Ok(())
}
