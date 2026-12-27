//! Sambungan ke Gemini lewat Interactions API.
//!
//! Modul ini tidak tahu apa pun tentang data kos. Pemanggil yang menentukan
//! alatnya dan menjalankannya.

mod aliran;
mod harga;

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use reqwest::{Client, StatusCode, header::CONTENT_TYPE};
use serde_json::{Value, json};

pub use harga::biaya;

use aliran::{Baris, Susunan};

const ALAMAT: &str = "https://generativelanguage.googleapis.com/v1beta/interactions?alt=sse";
const MODEL: &str = "gemini-3.5-flash-lite";
const TOKEN_KELUAR: u32 = 4096;

/// Jeda terlama tanpa kiriman apa pun sebelum dianggap putus.
const BATAS_DIAM: Duration = Duration::from_secs(30);

/// Tunggu sebelum mencoba lagi saat server Google penuh.
const JEDA_PENUH: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

#[derive(Clone)]
pub struct Gemini {
    klien: Client,
    kunci: Arc<str>,
    alamat: Arc<str>,
    model: Arc<str>,
    gratis: bool,
}

pub struct Permintaan<'a> {
    pub sistem: &'a str,
    /// Seluruh percakapan, karena Google diminta tidak menyimpannya.
    pub langkah: &'a [Value],
    pub alat: &'a [Value],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panggilan {
    pub id: String,
    pub nama: String,
    pub isian: Value,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub masuk: i64,
    /// Bagian dari `masuk` yang dibaca dari cache.
    pub cache: i64,
    /// Termasuk token berpikir, karena harganya sama.
    pub keluar: i64,
}

impl std::ops::AddAssign for Token {
    fn add_assign(&mut self, t: Self) {
        self.masuk += t.masuk;
        self.cache += t.cache;
        self.keluar += t.keluar;
    }
}

/// Satu jawaban model: teks, permintaan memakai alat, atau keduanya.
#[derive(Debug, Default)]
pub struct Giliran {
    /// Dikirim kembali apa adanya pada permintaan berikutnya.
    pub langkah: Vec<Value>,
    pub panggilan: Vec<Panggilan>,
    pub teks: String,
    pub token: Token,
    /// Berhenti sebelum selesai, misalnya karena terlalu panjang.
    pub terpotong: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Gagal {
    /// Kuota Google habis atau servernya penuh. Layak dicoba lagi nanti.
    #[error("Gemini sibuk: {0}")]
    Sibuk(String),
    #[error("Gemini menolak: {0}")]
    Ditolak(String),
    #[error("Gemini terputus: {0:#}")]
    Putus(#[from] anyhow::Error),
}

/// Isi yang diketik pengguna.
pub fn langkah_pengguna(teks: &str) -> Value {
    json!({ "type": "user_input", "content": [{ "type": "text", "text": teks }] })
}

pub fn langkah_asisten(teks: &str) -> Value {
    json!({ "type": "model_output", "content": [{ "type": "text", "text": teks }] })
}

pub fn langkah_hasil(p: &Panggilan, hasil: &Value) -> Value {
    json!({
        "type": "function_result",
        "name": p.nama,
        "call_id": p.id,
        "result": [{ "type": "text", "text": hasil.to_string() }],
    })
}

impl Gemini {
    /// Kosong bila kuncinya belum diisi. Fitur lain tetap berjalan.
    pub fn dari_lingkungan() -> anyhow::Result<Option<Self>> {
        let isi = |nama| std::env::var(nama).ok().filter(|t: &String| !t.is_empty());
        let Some(kunci) = isi("GEMINI_API_KEY") else {
            return Ok(None);
        };
        // Hanya diisi oleh uji browser.
        let alamat = isi("GEMINI_UJI").unwrap_or_else(|| ALAMAT.to_owned());
        let model = isi("GEMINI_MODEL").unwrap_or_else(|| MODEL.to_owned());
        let ai = Self::baru(&kunci, &model, &alamat)?;
        // Dianggap gratis kecuali dinyatakan lain, supaya peringatannya tidak pernah hilang karena lupa.
        let berbayar = isi("GEMINI_BERBAYAR").as_deref() == Some("ya");
        Ok(Some(if berbayar { ai } else { ai.versi_gratis() }))
    }

    /// Isi permintaan di versi gratis dipakai Google dan bisa dibaca orang.
    #[must_use]
    pub fn versi_gratis(self) -> Self {
        Self {
            gratis: true,
            ..self
        }
    }

    /// Untuk menilai model dengan data contoh, jadi kunci gratis juga boleh.
    pub fn untuk_penilaian(kunci: &str, model: &str) -> anyhow::Result<Self> {
        Self::baru(kunci, model, ALAMAT)
    }

    pub fn baru(kunci: &str, model: &str, alamat: &str) -> anyhow::Result<Self> {
        // Sama seperti di `kos-berkas`: gagal hanya bila sudah dipasang.
        #[expect(
            deprecated,
            reason = "penggantinya butuh kompilasi C yang jauh lebih lama"
        )]
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        Ok(Self {
            klien: Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .read_timeout(BATAS_DIAM)
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            kunci: kunci.into(),
            alamat: alamat.into(),
            model: model.into(),
            gratis: false,
        })
    }

    pub fn gratis(&self) -> bool {
        self.gratis
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// `saat_teks` menerima potongan jawaban begitu tiba.
    pub async fn kirim(
        &self,
        p: Permintaan<'_>,
        mut saat_teks: impl FnMut(&str),
    ) -> Result<Giliran, Gagal> {
        let isi = json!({
            "model": &*self.model,
            "system_instruction": p.sistem,
            "input": p.langkah,
            "tools": p.alat,
            "stream": true,
            // Tanpa ini Google menyimpan percakapannya sampai 55 hari.
            "store": false,
            "generation_config": { "max_output_tokens": TOKEN_KELUAR, "thinking_level": "low" },
        });
        let isi = isi.to_string();
        let mut jeda = JEDA_PENUH.iter();
        let mut jawaban = loop {
            let jawaban = self
                .klien
                .post(&*self.alamat)
                .header("x-goog-api-key", &*self.kunci)
                .header(CONTENT_TYPE, "application/json")
                .body(isi.clone())
                .send()
                .await
                .context("tidak bisa dihubungi")?;
            let status = jawaban.status();
            if status.is_success() {
                break jawaban;
            }
            let pesan = jawaban.text().await.unwrap_or_default();
            let sebab = format!("{status}: {}", ringkas(&pesan));
            // Server penuh biasanya hanya sebentar. Kuota habis tidak tertolong dengan mencoba lagi.
            if status == StatusCode::SERVICE_UNAVAILABLE
                && let Some(jeda) = jeda.next()
            {
                tokio::time::sleep(*jeda).await;
                continue;
            }
            if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                return Err(Gagal::Sibuk(sebab));
            }
            return Err(Gagal::Ditolak(sebab));
        };
        let mut baris = Baris::default();
        let mut susunan = Susunan::default();
        while let Some(potongan) = jawaban.chunk().await.context("aliran terputus")? {
            for data in baris.tambah(&potongan)? {
                susunan.terima(&data, &mut saat_teks)?;
            }
        }
        susunan.selesai()
    }
}

/// Pesan galat Google tanpa isi permintaannya, supaya data kos tidak masuk log.
fn ringkas(isi: &str) -> String {
    let json: Value = serde_json::from_str(isi).unwrap_or_default();
    let pesan = json["error"]["message"].as_str().unwrap_or("tanpa pesan");
    pesan.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, http::HeaderMap, routing::post};
    use std::sync::Mutex;

    async fn server(
        status: u16,
        isi: &'static str,
    ) -> (Gemini, Arc<Mutex<Vec<(HeaderMap, Value)>>>) {
        let terima = Arc::new(Mutex::new(Vec::new()));
        let catat = terima.clone();
        let rute = Router::new().route(
            "/",
            post(move |h: HeaderMap, b: String| async move {
                let isi_permintaan = serde_json::from_str(&b).expect("json");
                catat.lock().expect("kunci").push((h, isi_permintaan));
                (
                    axum::http::StatusCode::from_u16(status).expect("status"),
                    isi,
                )
            }),
        );
        let dengar = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let alamat = format!("http://{}/", dengar.local_addr().expect("alamat"));
        tokio::spawn(async move { axum::serve(dengar, rute).await });
        (
            Gemini::baru("kunci-uji", "model-uji", &alamat).expect("klien"),
            terima,
        )
    }

    #[tokio::test]
    async fn percakapan_diminta_tidak_disimpan() {
        let (ai, terima) = server(
            200,
            "data: {\"event_type\":\"interaction.completed\",\"interaction\":{\"status\":\"completed\"}}\n\n",
        )
        .await;
        let langkah = [langkah_pengguna("halo")];
        let p = Permintaan {
            sistem: "s",
            langkah: &langkah,
            alat: &[],
        };
        ai.kirim(p, |_| {}).await.expect("jawaban");
        let terima = terima.lock().expect("kunci");
        assert_eq!(terima[0].1["store"], false);
        assert_eq!(terima[0].0["x-goog-api-key"], "kunci-uji");
    }

    #[tokio::test]
    async fn kegagalan_dibedakan() {
        let langkah = [langkah_pengguna("halo")];
        let p = || Permintaan {
            sistem: "s",
            langkah: &langkah,
            alat: &[],
        };
        let (ai, _) = server(429, "").await;
        assert!(matches!(ai.kirim(p(), |_| {}).await, Err(Gagal::Sibuk(_))));
        let (ai, terima) = server(503, "").await;
        assert!(matches!(ai.kirim(p(), |_| {}).await, Err(Gagal::Sibuk(_))));
        assert_eq!(terima.lock().expect("kunci").len(), 3);
        let (ai, _) = server(400, "{\"error\":{\"message\":\"salah\"}}").await;
        let Err(Gagal::Ditolak(pesan)) = ai.kirim(p(), |_| {}).await else {
            panic!("harus ditolak");
        };
        assert!(pesan.ends_with("salah"), "{pesan}");
        // Aliran yang berhenti di tengah bukan jawaban yang sah.
        let (ai, _) = server(200, "data: {\"event_type\":\"interaction.created\"}\n\n").await;
        assert!(matches!(ai.kirim(p(), |_| {}).await, Err(Gagal::Putus(_))));
    }
}
