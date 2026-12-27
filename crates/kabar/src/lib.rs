//! Pengirim salinan notifikasi: push ke browser dan email lewat Resend.
//!
//! Saluran baru ditambahkan di sini. Kotak masuk di aplikasi tidak bergantung
//! pada salah satunya.

mod sandi;

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use jiff::{SignedDuration, Timestamp};
use reqwest::{
    Client, StatusCode, Url,
    header::{AUTHORIZATION, CONTENT_ENCODING, CONTENT_TYPE},
};

pub use sandi::{KunciServer, kunci_browser_sah};

const RESEND: &str = "https://api.resend.com/emails";
const ALAMAT_WEB: &str = "https://tom-kos.vercel.app";

/// Pesan yang belum diambil perangkat dibuang layanan push setelah sehari.
const UMUR_PUSH: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hasil {
    Terkirim,
    /// Langganannya sudah dicabut di perangkat, jadi tidak perlu dicoba lagi.
    Berakhir,
    /// Gangguan sementara. Layak dicoba lagi.
    Tertunda,
    /// Ditolak, dan akan tetap ditolak.
    Ditolak,
}

/// Alamat dan kunci yang diberikan browser saat pengguna mengizinkan push.
#[derive(Debug, Clone)]
pub struct Langganan {
    pub alamat: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
}

#[derive(Clone)]
struct Email {
    kunci: Arc<str>,
    dari: Arc<str>,
    alamat: Arc<str>,
}

#[derive(Clone)]
pub struct Pengirim {
    klien: Client,
    /// Awal tautan di email, sekaligus kontak untuk layanan push.
    web: Arc<str>,
    email: Option<Email>,
    /// Asal tambahan yang boleh menerima push. Hanya diisi oleh uji.
    push_uji: Option<Arc<str>>,
}

/// Alamat push datang dari browser pengguna. Tanpa daftar ini, siapa pun yang
/// masuk bisa menyuruh server menghubungi alamat mana saja.
fn layanan_push(alamat: &Url) -> bool {
    const LAYANAN: [&str; 4] = [
        "fcm.googleapis.com",
        "push.services.mozilla.com",
        "push.apple.com",
        "notify.windows.com",
    ];
    let host = alamat.host_str().unwrap_or_default();
    alamat.scheme() == "https"
        && alamat.port().is_none()
        && alamat.username().is_empty()
        && alamat.password().is_none()
        && LAYANAN.iter().any(|l| {
            host.strip_suffix(l)
                .is_some_and(|awal| awal.is_empty() || awal.ends_with('.'))
        })
}

fn nilai(status: StatusCode) -> Hasil {
    match status {
        s if s.is_success() => Hasil::Terkirim,
        StatusCode::NOT_FOUND | StatusCode::GONE => Hasil::Berakhir,
        // Resend menjawab 409 bila permintaan yang sama sedang diproses.
        StatusCode::TOO_MANY_REQUESTS | StatusCode::REQUEST_TIMEOUT | StatusCode::CONFLICT => {
            Hasil::Tertunda
        }
        s if s.is_server_error() => Hasil::Tertunda,
        _ => Hasil::Ditolak,
    }
}

impl Pengirim {
    /// Tanpa `RESEND_API_KEY` dan `EMAIL_DARI`, email mati dan push tetap jalan.
    pub fn dari_lingkungan() -> anyhow::Result<Self> {
        let isi = |nama| std::env::var(nama).ok().filter(|t: &String| !t.is_empty());
        let email = isi("RESEND_API_KEY")
            .zip(isi("EMAIL_DARI"))
            .map(|(kunci, dari)| Email {
                kunci: kunci.into(),
                dari: dari.into(),
                alamat: RESEND.into(),
            });
        Ok(Self {
            klien: klien()?,
            web: isi("ALAMAT_WEB")
                .unwrap_or_else(|| ALAMAT_WEB.to_owned())
                .trim_end_matches('/')
                .into(),
            email,
            push_uji: isi("PUSH_UJI").map(Into::into),
        })
    }

    /// Untuk uji: semua pesan dikirim ke satu server tiruan.
    pub fn tiruan(asal: &str) -> anyhow::Result<Self> {
        Ok(Self {
            klien: klien()?,
            web: ALAMAT_WEB.into(),
            email: Some(Email {
                kunci: "kunci-uji".into(),
                dari: "Tom Kos <kabar@uji.test>".into(),
                alamat: format!("{asal}/emails").into(),
            }),
            push_uji: Some(asal.into()),
        })
    }

    pub fn email_aktif(&self) -> bool {
        self.email.is_some()
    }

    pub fn alamat_web(&self, path: &str) -> String {
        format!("{}{path}", self.web)
    }

    pub fn alamat_push_sah(&self, alamat: &str) -> bool {
        Url::parse(alamat).is_ok_and(|a| {
            layanan_push(&a)
                || self
                    .push_uji
                    .as_ref()
                    .is_some_and(|u| a.origin().ascii_serialization() == **u)
        })
    }

    /// `topik` membuat layanan push mengganti pesan lama yang belum sampai,
    /// bukan mengantar keduanya.
    pub async fn push(
        &self,
        kunci: &KunciServer,
        ke: &Langganan,
        topik: &str,
        isi: &[u8],
    ) -> anyhow::Result<Hasil> {
        if !self.alamat_push_sah(&ke.alamat) {
            return Ok(Hasil::Ditolak);
        }
        let alamat = Url::parse(&ke.alamat)?;
        let sampai = Timestamp::now() + SignedDuration::from_hours(12);
        let izin = kunci.izin(
            &alamat.origin().ascii_serialization(),
            &self.web,
            sampai.as_second(),
        )?;
        let jawaban = self
            .klien
            .post(alamat)
            .header(AUTHORIZATION, izin)
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(CONTENT_ENCODING, "aes128gcm")
            .header("ttl", UMUR_PUSH)
            .header("urgency", "high")
            .header("topic", topik)
            .body(sandi::sandikan(isi, &ke.p256dh, &ke.auth)?)
            .send()
            .await;
        Ok(periksa("push", jawaban).await)
    }

    /// `kunci` membuat Resend mengabaikan kiriman ulang selama 24 jam.
    pub async fn kirim_email(
        &self,
        ke: &str,
        kunci: &str,
        judul: &str,
        isi: &str,
    ) -> anyhow::Result<Hasil> {
        let email = self.email.as_ref().context("email belum disiapkan")?;
        let surat = serde_json::json!({
            "from": &*email.dari,
            "to": [ke],
            "subject": judul,
            "text": isi,
        });
        let jawaban = self
            .klien
            .post(&*email.alamat)
            .header(AUTHORIZATION, format!("Bearer {}", email.kunci))
            .header(CONTENT_TYPE, "application/json")
            .header("idempotency-key", kunci)
            .body(surat.to_string())
            .send()
            .await;
        Ok(periksa("email", jawaban).await)
    }
}

fn klien() -> anyhow::Result<Client> {
    // Sama seperti di `kos-berkas`: gagal hanya bila sudah dipasang.
    #[expect(
        deprecated,
        reason = "penggantinya butuh kompilasi C yang jauh lebih lama"
    )]
    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();
    Ok(Client::builder()
        // Resend menolak permintaan tanpa nama pengirim.
        .user_agent("kos-api/0.1")
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}

/// Alamat push adalah rahasia perangkat, jadi galatnya dicatat tanpa alamat.
async fn periksa(saluran: &str, jawaban: reqwest::Result<reqwest::Response>) -> Hasil {
    let jawaban = match jawaban {
        Ok(j) => j,
        Err(e) => {
            tracing::warn!(saluran, sebab = %e.without_url(), "kabar belum terkirim");
            return Hasil::Tertunda;
        }
    };
    let status = jawaban.status();
    let hasil = nilai(status);
    if matches!(hasil, Hasil::Tertunda | Hasil::Ditolak) {
        let isi: String = jawaban
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        tracing::warn!(saluran, %status, isi, "kabar belum terkirim");
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use axum::{Router, body::Bytes, extract::State, http::HeaderMap, routing::post};

    #[test]
    fn push_hanya_ke_layanan_browser() {
        let p = Pengirim::tiruan("http://127.0.0.1:1").expect("pengirim");
        for baik in [
            "https://fcm.googleapis.com/fcm/send/a:b",
            "https://updates.push.services.mozilla.com/wpush/v2/a",
            "https://web.push.apple.com/QA",
            "https://wns2-sg2p.notify.windows.com/w/?token=a",
            "http://127.0.0.1:1/a",
        ] {
            assert!(p.alamat_push_sah(baik), "{baik}");
        }
        for buruk in [
            "http://fcm.googleapis.com/a",
            "https://fcm.googleapis.com:8443/a",
            "https://jahatfcm.googleapis.com/a",
            "https://fcm.googleapis.com.jahat.test/a",
            "https://a@fcm.googleapis.com/a",
            "http://127.0.0.1:2/a",
            "http://169.254.169.254/latest",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!p.alamat_push_sah(buruk), "{buruk}");
        }
    }

    type Catatan = Arc<Mutex<Vec<(HeaderMap, Bytes)>>>;

    #[tokio::test]
    async fn permintaan_push_dan_email_lengkap() {
        let catatan = Catatan::default();
        let terima = |State(c): State<Catatan>, h: HeaderMap, b: Bytes| async move {
            c.lock().expect("kunci").push((h, b));
        };
        let app = Router::new()
            .route("/p", post(terima))
            .route("/emails", post(terima))
            .route("/hilang", post(|| async { StatusCode::GONE }))
            .route("/penuh", post(|| async { StatusCode::TOO_MANY_REQUESTS }))
            .route("/salah", post(|| async { StatusCode::BAD_REQUEST }))
            .with_state(catatan.clone());
        let pendengar = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let asal = format!("http://{}", pendengar.local_addr().expect("alamat"));
        tokio::spawn(async move { axum::serve(pendengar, app).await });

        let p = Pengirim::tiruan(&asal).expect("pengirim");
        let (pkcs8, publik) = KunciServer::buat().expect("kunci");
        let kunci = KunciServer::baca(&pkcs8).expect("kunci");
        let ke = |path: &str| Langganan {
            alamat: format!("{asal}{path}"),
            p256dh: publik.clone(),
            auth: vec![1; 16],
        };
        for (path, harapan) in [
            ("/p", Hasil::Terkirim),
            ("/hilang", Hasil::Berakhir),
            ("/penuh", Hasil::Tertunda),
            ("/salah", Hasil::Ditolak),
        ] {
            let hasil = p.push(&kunci, &ke(path), "topik", b"halo").await;
            assert_eq!(hasil.expect("push"), harapan, "{path}");
        }
        let hasil = p.kirim_email("a@uji.test", "kabar-1", "Judul", "Isi").await;
        assert_eq!(hasil.expect("email"), Hasil::Terkirim);

        let catatan = catatan.lock().expect("kunci");
        let (push, isi) = &catatan[0];
        assert_eq!(push["content-encoding"], "aes128gcm");
        assert_eq!(push["ttl"], "86400");
        assert_eq!(push["topic"], "topik");
        assert!(
            push["authorization"]
                .to_str()
                .expect("teks")
                .starts_with("vapid t=")
        );
        assert!(!isi.windows(4).any(|w| w == b"halo"));
        let (email, isi) = &catatan[1];
        assert_eq!(email["authorization"], "Bearer kunci-uji");
        assert_eq!(email["idempotency-key"], "kabar-1");
        assert!(email.contains_key("user-agent"));
        let isi: serde_json::Value = serde_json::from_slice(isi).expect("json");
        assert_eq!(isi["to"][0], "a@uji.test");
        assert_eq!(isi["text"], "Isi");
    }
}
