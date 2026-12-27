use anyhow::{Context, bail};
use kos_ai::Gemini;
use kos_api::{Aplikasi, aplikasi, openapi, rahasia};
use kos_bayar::Midtrans;
use kos_berkas::Gudang;
use kos_domain::akun::Identitas;
use kos_kabar::Pengirim;
use sqlx::PgPool;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        None | Some("jalan") => jalan().await,
        Some("migrasi") => migrasi().await,
        Some("migrasi-tertunda") => {
            for nama in kos_db::migrasi_tertunda(&sambung_langsung()?).await? {
                println!("{nama}");
            }
            Ok(())
        }
        Some("pulihkan") => pulihkan().await,
        Some("tautan-sandi") => tautan_sandi().await,
        Some("pemakaian") => pemakaian().await,
        Some("admin") => admin().await,
        Some("lepas-dua-langkah") => lepas_dua_langkah().await,
        Some("openapi") => {
            println!("{}", openapi().to_pretty_json()?);
            Ok(())
        }
        Some(lain) => bail!(
            "perintah tidak dikenal: {lain}. Pilihan: jalan, migrasi, migrasi-tertunda, pulihkan, tautan-sandi, pemakaian, admin, lepas-dua-langkah, openapi"
        ),
    }
}

fn env(nama: &str) -> anyhow::Result<String> {
    std::env::var(nama).with_context(|| format!("variabel {nama} belum diisi, lihat .env.example"))
}

fn sambung_langsung() -> anyhow::Result<PgPool> {
    let url = env("DATABASE_URL")?;
    Ok(kos_db::sambung(&kos_db::alamat_langsung(&url))?)
}

async fn migrasi() -> anyhow::Result<()> {
    let pool = sambung_langsung()?;
    kos_db::MIGRASI.run(&pool).await?;
    kos_worker::siapkan_antrean(&pool).await?;
    println!("Migrasi database selesai.");
    Ok(())
}

/// Pulihkan berkas cadangan ke database kosong di `DATABASE_URL_TUJUAN`.
/// Database yang sedang dipakai aplikasi tidak pernah menjadi tujuannya.
async fn pulihkan() -> anyhow::Result<()> {
    let berkas = std::env::args()
        .nth(2)
        .context("sebutkan berkas cadangannya")?;
    kos_worker::pulihkan(berkas.as_ref(), &env("DATABASE_URL_TUJUAN")?).await?;
    println!("Cadangan selesai dipulihkan.");
    Ok(())
}

/// Untuk admin platform: tautan kata sandi baru bagi owner yang lupa.
/// Hanya token yang dicetak. Alamat lengkapnya disusun oleh skrip pemanggil.
async fn tautan_sandi() -> anyhow::Result<()> {
    let teks = std::env::args().nth(2).unwrap_or_default();
    let identitas = Identitas::baca(&teks).context("isi email atau nomor HP yang benar")?;
    let (token, hash) = rahasia::token()?;
    if !kos_db::akun::tautan_sandi_admin(&sambung_langsung()?, &identitas, &hash).await? {
        bail!("tidak ada akun dengan email atau nomor HP itu");
    }
    println!("{token}");
    Ok(())
}

/// Jadikan sebuah akun admin platform, atau cabut dengan `--cabut`.
async fn admin() -> anyhow::Result<()> {
    let teks = std::env::args().nth(2).unwrap_or_default();
    let cabut = std::env::args().nth(3).as_deref() == Some("--cabut");
    let identitas = Identitas::baca(&teks).context("isi email atau nomor HP yang benar")?;
    if !kos_db::langganan::atur_admin(&sambung_langsung()?, &identitas, !cabut).await? {
        bail!("tidak ada akun dengan email atau nomor HP itu");
    }
    println!(
        "{}",
        if cabut {
            "Akun itu bukan admin platform lagi."
        } else {
            "Akun itu sekarang admin platform. Buka /admin setelah masuk."
        }
    );
    Ok(())
}

/// Untuk admin platform: matikan verifikasi dua langkah milik orang yang
/// kehilangan HP dan kode cadangannya. Semua perangkatnya ikut dikeluarkan.
async fn lepas_dua_langkah() -> anyhow::Result<()> {
    let teks = std::env::args().nth(2).unwrap_or_default();
    let identitas = Identitas::baca(&teks).context("isi email atau nomor HP yang benar")?;
    if !kos_db::dua_langkah::lepas(&sambung_langsung()?, &identitas).await? {
        bail!("akun itu tidak ada, atau tidak memakai verifikasi dua langkah");
    }
    println!("Verifikasi dua langkah akun itu sudah dimatikan.");
    Ok(())
}

/// Untuk admin platform: angka pilot 30 hari terakhir. Hanya membaca.
async fn pemakaian() -> anyhow::Result<()> {
    for p in kos_db::pemakaian::pemakaian(&sambung_langsung()?).await? {
        let dari_semua = |jumlah: i64, semua: i64| match semua {
            0 => "belum ada".to_owned(),
            _ => format!("{jumlah} dari {semua} ({}%)", jumlah * 100 / semua),
        };
        println!("{}", p.organisasi);
        println!(
            "  3D dibanding daftar   : {} dan {} kali dibuka pengelola, {} kali oleh penghuni",
            p.bangunan_3d, p.daftar_kamar, p.kamar_3d_penghuni
        );
        println!(
            "  Pengingat yang dibuka : {}",
            dari_semua(p.pengingat_dibuka, p.pengingat)
        );
        println!(
            "  Mencatat pembayaran   : {}",
            p.detik_pembayaran.map_or("belum ada".to_owned(), |d| {
                format!("rata-rata {d} detik dari {} kali", p.pembayaran)
            })
        );
        println!(
            "  Penghuni yang aktif   : {}, {} sudah punya akun\n",
            dari_semua(p.penghuni_aktif, p.penghuni),
            p.penghuni_berakun
        );
    }
    Ok(())
}

async fn jalan() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();
    let database = env("DATABASE_URL")?;
    let pool = kos_db::sambung(&database)?;
    let gudang = Gudang::dari_lingkungan().unwrap_or_else(|sebab| {
        tracing::error!(%sebab, "penyimpanan berkas tidak bisa dipakai");
        Gudang::Mati
    });
    if !gudang.aktif() {
        tracing::warn!("penyimpanan berkas mati: bukti transfer dan cadangan tidak tersedia");
    }
    let pengirim = Pengirim::dari_lingkungan()?;
    if !pengirim.email_aktif() {
        tracing::warn!("email mati: isi RESEND_API_KEY dan EMAIL_DARI untuk menyalakannya");
    }
    let ai = Gemini::dari_lingkungan()?;
    match &ai {
        None => tracing::warn!("asisten AI mati: isi GEMINI_API_KEY untuk menyalakannya"),
        Some(ai) if ai.gratis() => {
            tracing::warn!("asisten AI memakai versi gratis: isinya dipakai Google");
        }
        Some(_) => {}
    }
    let midtrans = Midtrans::dari_lingkungan(&pengirim.alamat_web("")).unwrap_or_else(|sebab| {
        tracing::error!(
            sebab = format!("{sebab:#}"),
            "pembayaran online tidak bisa dipakai"
        );
        None
    });
    if midtrans.is_none() {
        tracing::warn!("pembayaran online mati: isi KUNCI_PEMBAYARAN untuk menyalakannya");
    }
    let pendengar = TcpListener::bind(env("ALAMAT_API")?).await?;
    tracing::info!(alamat = %pendengar.local_addr()?, "API siap");
    let aplikasi = aplikasi(Aplikasi {
        pool: pool.clone(),
        gudang,
        pengirim,
        ai,
        midtrans,
        database: Some(database.into()),
        rahasia_cron: env("CRON_SECRET")
            .ok()
            .filter(|r| r.len() >= 16)
            .map(Into::into),
    });
    axum::serve(pendengar, aplikasi)
        .with_graceful_shutdown(berhenti())
        .await?;
    pool.close().await;
    Ok(())
}

/// Selesai saat Ctrl+C atau SIGTERM dari server.
async fn berhenti() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        Err(_) => {
            tokio::signal::ctrl_c().await.ok();
        }
    }
}
