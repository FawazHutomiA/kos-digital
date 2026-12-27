//! Mengirim salinan kotak masuk ke perangkat, dan email bila push tidak sampai.

use std::time::Duration;

use anyhow::Context;
use kos_db::notifikasi::{self, Kiriman, Langganan as LanggananDb};
use kos_kabar::{Hasil, KunciServer, Langganan, Pengirim};
use sqlx::PgPool;
use tokio::{task::JoinSet, time::Instant};
use uuid::Uuid;

/// Kabar yang dikirim bersamaan.
const SEKALIGUS: i64 = 10;

/// Setelah sekian percobaan push yang tertunda, email dikirim juga.
const COBA_PUSH: i16 = 3;

fn ke(l: &LanggananDb) -> Langganan {
    Langganan {
        alamat: l.alamat.clone(),
        p256dh: l.p256dh.clone(),
        auth: l.auth.clone(),
    }
}

/// PKCS #8 dan bagian publiknya. Dibuat saat pertama dibutuhkan.
pub async fn kunci_push(pool: &PgPool) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
    if let Some(k) = notifikasi::kunci_push(pool).await? {
        return Ok(k);
    }
    let (pkcs8, publik) = KunciServer::buat()?;
    notifikasi::simpan_kunci_push(pool, &pkcs8, &publik).await?;
    notifikasi::kunci_push(pool)
        .await?
        .context("kunci push tidak tersimpan")
}

fn isi_push(judul: &str, isi: &str, url: &str, id: &str) -> Vec<u8> {
    serde_json::json!({ "judul": judul, "isi": isi, "url": url, "id": id })
        .to_string()
        .into_bytes()
}

/// Kirim pesan percobaan ke satu perangkat.
pub async fn coba_push(pool: &PgPool, p: &Pengirim, l: &LanggananDb) -> anyhow::Result<Hasil> {
    let kunci = KunciServer::baca(&kunci_push(pool).await?.0)?;
    let isi = isi_push(
        "Pemberitahuan sudah menyala",
        "Kabar dari kos akan muncul seperti ini.",
        "/akun",
        "coba",
    );
    let hasil = p.push(&kunci, &ke(l), "coba", &isi).await?;
    if hasil == Hasil::Berakhir {
        notifikasi::hapus_langganan(pool, &l.alamat).await?;
    }
    Ok(hasil)
}

/// Kirim semua yang tertunda, dari satu organisasi atau semuanya. Hasilnya
/// jumlah kabar yang selesai diurus.
pub async fn kirim(
    pool: &PgPool,
    pengirim: &Pengirim,
    organisasi: Option<Uuid>,
    batas: Duration,
) -> anyhow::Result<usize> {
    let akhir = Instant::now() + batas;
    let mut selesai = 0;
    while Instant::now() < akhir {
        let kiriman = notifikasi::ambil_kiriman(pool, organisasi, SEKALIGUS).await?;
        if kiriman.is_empty() {
            break;
        }
        let pkcs8 = kunci_push(pool).await?.0;
        let mut tugas = JoinSet::new();
        for k in kiriman {
            let (pool, pengirim, pkcs8) = (pool.clone(), pengirim.clone(), pkcs8.clone());
            tugas.spawn(async move { satu(&pool, &pengirim, &pkcs8, &k).await });
        }
        while let Some(hasil) = tugas.join_next().await {
            match hasil? {
                Ok(true) => selesai += 1,
                Ok(false) => {}
                // Kabarnya diambil lagi oleh jadwal berikutnya.
                Err(e) => tracing::warn!(sebab = format!("{e:#}"), "satu kabar gagal dikirim"),
            }
        }
    }
    Ok(selesai)
}

/// Salah bila masih perlu dicoba lagi.
async fn satu(pool: &PgPool, p: &Pengirim, pkcs8: &[u8], k: &Kiriman) -> anyhow::Result<bool> {
    let url = format!("/kos/{}{}", k.organisasi_id, k.tujuan);
    let isi = isi_push(&k.judul, &k.isi, &url, &k.id.to_string());
    let topik = k.id.simple().to_string();
    let kunci = KunciServer::baca(pkcs8)?;
    let (mut sampai, mut tertunda) = (false, false);
    for l in notifikasi::langganan(pool, k.pengguna_id).await? {
        match p.push(&kunci, &ke(&l), &topik, &isi).await? {
            Hasil::Terkirim => sampai = true,
            Hasil::Berakhir => notifikasi::hapus_langganan(pool, &l.alamat).await?,
            Hasil::Tertunda => tertunda = true,
            Hasil::Ditolak => {}
        }
    }
    if !sampai && tertunda && k.percobaan < COBA_PUSH {
        return Ok(false);
    }
    if let Some(email) = k.email.as_deref().filter(|_| !sampai && p.email_aktif()) {
        let surat = format!(
            "{}\n\n{}\n{}\n\nEmail ini dikirim karena akun Anda terdaftar di {}. Untuk berhenti menerimanya, buka {}",
            k.isi,
            k.organisasi,
            p.alamat_web(&url),
            k.organisasi,
            p.alamat_web("/akun"),
        );
        let hasil = p
            .kirim_email(email, &k.id.to_string(), &k.judul, &surat)
            .await?;
        if hasil == Hasil::Tertunda {
            return Ok(false);
        }
    }
    notifikasi::selesai_kirim(pool, k.id).await?;
    Ok(true)
}
