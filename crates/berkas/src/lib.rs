//! Penyimpanan berkas: Vercel Blob di production, folder biasa untuk uji.
//!
//! Penyimpanannya privat. Alamat berkas tidak bisa dibuka tanpa kata kunci, dan
//! kata kunci itu hanya ada di server.

use std::{path::PathBuf, time::Duration};

use anyhow::{Context, bail};
use reqwest::{Client, StatusCode, header::AUTHORIZATION};

/// Dari `@vercel/blob` 3.0.1. Vercel belum punya pustaka resmi untuk Rust.
const ALAMAT: &str = "https://vercel.com/api/blob";
const VERSI: &str = "13";

#[derive(Clone)]
pub enum Gudang {
    /// Penyimpanan belum disambungkan. Fitur yang membutuhkannya dimatikan.
    Mati,
    Folder(PathBuf),
    Blob(Blob),
}

#[derive(Clone)]
pub struct Blob {
    klien: Client,
    token: String,
    /// Alamat untuk menyimpan dan menghapus.
    kelola: String,
    /// Alamat untuk membaca.
    baca: String,
}

impl Blob {
    /// `kelola` dan `baca` hanya diisi oleh uji.
    fn baru(token: String, kelola: Option<String>, baca: Option<String>) -> anyhow::Result<Self> {
        // Token berbentuk vercel_blob_rw_<ID penyimpanan>_<rahasia>.
        let id = token
            .split('_')
            .nth(3)
            .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
            .context("bentuk token penyimpanan tidak dikenal")?
            .to_lowercase();
        // Pustaka yang sama dengan sambungan database, jadi tidak ada dua yang ikut
        // dikompilasi. Gagal hanya bila sudah dipasang, dan itu tidak apa-apa.
        #[expect(
            deprecated,
            reason = "penggantinya butuh kompilasi C yang jauh lebih lama"
        )]
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        let klien = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(40))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            klien,
            token,
            kelola: kelola.unwrap_or_else(|| ALAMAT.to_owned()),
            baca: baca.unwrap_or_else(|| format!("https://{id}.private.blob.vercel-storage.com")),
        })
    }

    fn izin(&self) -> String {
        format!("Bearer {}", self.token)
    }
}

/// Letak berkas selalu buatan aplikasi, jadi hanya bentuk sederhana yang diterima.
fn periksa_letak(letak: &str) -> anyhow::Result<()> {
    let sah = letak.split('/').all(|b| {
        !b.is_empty()
            && !b.starts_with('.')
            && b.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
    });
    if !sah {
        bail!("letak berkas tidak sah");
    }
    Ok(())
}

impl Gudang {
    /// Dari variabel lingkungan. Pengaturan yang salah tidak mematikan aplikasi.
    pub fn dari_lingkungan() -> anyhow::Result<Self> {
        let isi = |nama| std::env::var(nama).ok().filter(|t: &String| !t.is_empty());
        if let Some(token) = isi("BLOB_READ_WRITE_TOKEN") {
            return Ok(Self::Blob(Blob::baru(token, None, None)?));
        }
        Ok(isi("BERKAS_FOLDER").map_or(Self::Mati, |f| Self::Folder(f.into())))
    }

    pub fn aktif(&self) -> bool {
        !matches!(self, Self::Mati)
    }

    /// Menimpa berkas lama di letak yang sama.
    pub async fn simpan(&self, letak: &str, jenis: &str, isi: Vec<u8>) -> anyhow::Result<()> {
        periksa_letak(letak)?;
        match self {
            Self::Mati => bail!("penyimpanan berkas belum disambungkan"),
            Self::Folder(akar) => {
                let tujuan = akar.join(letak);
                if let Some(induk) = tujuan.parent() {
                    tokio::fs::create_dir_all(induk).await?;
                }
                tokio::fs::write(tujuan, isi).await?;
            }
            Self::Blob(b) => {
                let jawaban = b
                    .klien
                    .put(format!("{}/?pathname={letak}", b.kelola))
                    .header(AUTHORIZATION, b.izin())
                    .header("x-api-version", VERSI)
                    .header("x-vercel-blob-access", "private")
                    .header("x-content-type", jenis)
                    .header("x-add-random-suffix", "0")
                    .header("x-allow-overwrite", "1")
                    .body(isi)
                    .send()
                    .await?;
                berhasil(jawaban, "menyimpan").await?;
            }
        }
        Ok(())
    }

    /// Kosong bila berkasnya tidak ada.
    pub async fn baca(&self, letak: &str) -> anyhow::Result<Option<Vec<u8>>> {
        periksa_letak(letak)?;
        match self {
            Self::Mati => bail!("penyimpanan berkas belum disambungkan"),
            Self::Folder(akar) => match tokio::fs::read(akar.join(letak)).await {
                Ok(isi) => Ok(Some(isi)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            },
            Self::Blob(b) => {
                let jawaban = b
                    .klien
                    .get(format!("{}/{letak}", b.baca))
                    .header(AUTHORIZATION, b.izin())
                    .send()
                    .await?;
                if jawaban.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                let jawaban = berhasil(jawaban, "membaca").await?;
                Ok(Some(jawaban.bytes().await?.to_vec()))
            }
        }
    }

    /// Berkas yang sudah tidak ada dianggap berhasil dihapus.
    pub async fn hapus(&self, letak: &[String]) -> anyhow::Result<()> {
        for l in letak {
            periksa_letak(l)?;
        }
        match self {
            Self::Mati => {}
            Self::Folder(akar) => {
                for l in letak {
                    match tokio::fs::remove_file(akar.join(l)).await {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                        _ => {}
                    }
                }
            }
            Self::Blob(b) => {
                // Vercel menerima paling banyak 1.000 alamat sekali kirim.
                for sebagian in letak.chunks(500) {
                    let alamat: Vec<String> =
                        sebagian.iter().map(|l| format!("{}/{l}", b.baca)).collect();
                    let jawaban = b
                        .klien
                        .post(format!("{}/delete", b.kelola))
                        .header(AUTHORIZATION, b.izin())
                        .header("x-api-version", VERSI)
                        .header("content-type", "application/json")
                        .body(serde_json::json!({ "urls": alamat }).to_string())
                        .send()
                        .await?;
                    berhasil(jawaban, "menghapus").await?;
                }
            }
        }
        Ok(())
    }
}

/// Isi jawaban yang gagal ikut dicatat, karena hanya itu penjelasannya.
async fn berhasil(jawaban: reqwest::Response, sedang: &str) -> anyhow::Result<reqwest::Response> {
    let status = jawaban.status();
    if status.is_success() {
        return Ok(jawaban);
    }
    let isi: String = jawaban.text().await?.chars().take(300).collect();
    bail!("gagal {sedang} berkas: {status} {isi}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use axum::{
        Router,
        body::Bytes,
        extract::{Path, Query, State},
        http::HeaderMap,
        routing::{get, post, put},
    };

    const TOKEN: &str = "vercel_blob_rw_AbC123_rahasia";

    #[test]
    fn letak_yang_keluar_dari_folder_ditolak() {
        for baik in ["bukti/a-1/b", "cadangan/2026-12-26.dump"] {
            assert!(periksa_letak(baik).is_ok(), "{baik}");
        }
        for buruk in ["", "/a", "a//b", "../a", "a/../b", "a?b", "a/b c", ".env"] {
            assert!(periksa_letak(buruk).is_err(), "{buruk}");
        }
    }

    #[tokio::test]
    async fn folder_menyimpan_membaca_dan_menghapus() {
        let akar = std::env::temp_dir().join(format!("kos-berkas-{}", std::process::id()));
        coba(&Gudang::Folder(akar.clone())).await;
        std::fs::remove_dir_all(akar).expect("bersihkan");
    }

    async fn coba(g: &Gudang) {
        let letak = "bukti/a/b";
        assert_eq!(g.baca(letak).await.expect("baca"), None);
        for isi in [b"satu".to_vec(), b"dua".to_vec()] {
            g.simpan(letak, "image/png", isi.clone())
                .await
                .expect("simpan");
            assert_eq!(g.baca(letak).await.expect("baca"), Some(isi));
        }
        for _ in 0..2 {
            g.hapus(&[letak.to_owned()]).await.expect("hapus");
        }
        assert_eq!(g.baca(letak).await.expect("baca"), None);
    }

    type Isi = Arc<Mutex<HashMap<String, Bytes>>>;

    fn sah(h: &HeaderMap) {
        assert_eq!(h["authorization"], format!("Bearer {TOKEN}"));
    }

    /// Tiruan Vercel Blob dengan aturan yang sama seperti di pustaka resminya.
    #[tokio::test]
    async fn blob_memakai_bentuk_permintaan_vercel() {
        let isi = Isi::default();
        let app = Router::new()
            .route(
                "/kelola/",
                put(
                    |State(s): State<Isi>,
                     Query(q): Query<HashMap<String, String>>,
                     h: HeaderMap,
                     b: Bytes| async move {
                        sah(&h);
                        assert_eq!(h["x-api-version"], VERSI);
                        assert_eq!(h["x-vercel-blob-access"], "private");
                        assert_eq!(h["x-content-type"], "image/png");
                        s.lock().expect("kunci").insert(q["pathname"].clone(), b);
                    },
                ),
            )
            .route(
                "/kelola/delete",
                post(|State(s): State<Isi>, h: HeaderMap, b: Bytes| async move {
                    sah(&h);
                    let isi: serde_json::Value = serde_json::from_slice(&b).expect("json");
                    for u in isi["urls"].as_array().expect("urls") {
                        let u = u.as_str().expect("teks");
                        let (_, letak) = u.split_once("/baca/").expect("alamat baca");
                        s.lock().expect("kunci").remove(letak);
                    }
                }),
            )
            .route(
                "/baca/{*letak}",
                get(
                    |State(s): State<Isi>, h: HeaderMap, Path(l): Path<String>| async move {
                        sah(&h);
                        s.lock()
                            .expect("kunci")
                            .get(&l)
                            .cloned()
                            .ok_or(StatusCode::NOT_FOUND)
                    },
                ),
            )
            .with_state(isi);
        let pendengar = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let alamat = format!("http://{}", pendengar.local_addr().expect("alamat"));
        tokio::spawn(async move { axum::serve(pendengar, app).await });
        let blob = Blob::baru(
            TOKEN.into(),
            Some(format!("{alamat}/kelola")),
            Some(format!("{alamat}/baca")),
        )
        .expect("klien");
        coba(&Gudang::Blob(blob)).await;

        let buntu = Blob::baru(TOKEN.into(), Some(format!("{alamat}/salah")), None).expect("klien");
        let galat = Gudang::Blob(buntu)
            .simpan("a", "image/png", vec![1])
            .await
            .expect_err("alamat salah");
        assert!(!format!("{galat:#}").contains("rahasia"));
    }

    #[test]
    fn alamat_baca_dari_token() {
        let b = Blob::baru(TOKEN.into(), None, None).expect("klien");
        assert_eq!(b.baca, "https://abc123.private.blob.vercel-storage.com");
        assert!(Blob::baru("salah".into(), None, None).is_err());
    }
}
