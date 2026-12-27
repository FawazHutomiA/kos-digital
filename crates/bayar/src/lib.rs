//! Sambungan ke Midtrans dengan akun milik setiap owner.
//!
//! Modul ini tidak tahu apa pun tentang tagihan. Kabar dari Midtrans hanya
//! dipakai sebagai tanda untuk bertanya balik lewat [`Midtrans::keadaan`], jadi
//! urutan datangnya tidak berpengaruh.

mod brankas;
mod keadaan;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, anyhow};
use jiff::Timestamp;
use reqwest::{
    Client, Method,
    header::{ACCEPT, CONTENT_TYPE},
};
use ring::digest::{SHA512, digest};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use brankas::Brankas;
pub use keadaan::{Keadaan, Kembali, Lunas};

/// Yang ditawarkan di halaman bayar. Midtrans hanya menampilkan yang aktif di akunnya.
const CARA: &[&str] = &[
    "other_qris",
    "bca_va",
    "bni_va",
    "bri_va",
    "permata_va",
    "cimb_va",
    "bsi_va",
    "echannel",
];

/// Umur halaman bayar dan nomor virtual account-nya.
pub const UMUR_JAM: i64 = 24;

/// Server key yang sudah dibuka, beserta lingkungannya.
#[derive(Clone)]
pub struct Akun {
    pub kunci: Arc<str>,
    /// Akun percobaan.
    pub uji: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Gagal {
    #[error("server key ditolak Midtrans")]
    KunciDitolak,
    /// Permintaannya sampai dan jelas tidak diterima.
    #[error("Midtrans menolak: {0}")]
    Ditolak(String),
    /// Tidak diketahui apakah permintaannya diterima.
    #[error("Midtrans terputus: {0:#}")]
    Putus(#[from] anyhow::Error),
}

pub struct Pesanan<'a> {
    pub id: Uuid,
    pub jumlah: i64,
    /// Yang tertulis di halaman bayar. Tidak memuat nama penghuni.
    pub keterangan: &'a str,
    /// Halaman yang dibuka setelah membayar, dimulai dengan garis miring.
    pub kembali_ke: &'a str,
    pub mulai: Timestamp,
}

#[derive(Clone)]
pub struct Midtrans {
    klien: Client,
    brankas: Arc<Brankas>,
    web: Arc<str>,
    /// Server tiruan. Hanya diisi oleh uji.
    tiruan: Option<Arc<str>>,
}

impl Midtrans {
    /// Kosong bila `KUNCI_PEMBAYARAN` belum diisi. Fitur lain tetap berjalan.
    pub fn dari_lingkungan(web: &str) -> anyhow::Result<Option<Self>> {
        let isi = |nama| std::env::var(nama).ok().filter(|t: &String| !t.is_empty());
        let Some(kunci) = isi("KUNCI_PEMBAYARAN") else {
            return Ok(None);
        };
        Self::baru(&kunci, web, isi("MIDTRANS_UJI").as_deref()).map(Some)
    }

    /// `kunci` berisi 64 angka heksadesimal.
    pub fn baru(kunci: &str, web: &str, tiruan: Option<&str>) -> anyhow::Result<Self> {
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
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            brankas: Arc::new(Brankas::baru(kunci)?),
            web: web.into(),
            tiruan: tiruan.map(Into::into),
        })
    }

    /// Enkripsi server key untuk disimpan. Terikat pada `pemilik`, jadi tidak
    /// bisa dipindahkan ke baris lain.
    pub fn kunci_rapat(&self, kunci: &str, pemilik: Uuid) -> anyhow::Result<Vec<u8>> {
        self.brankas.tutup(kunci.as_bytes(), pemilik.as_bytes())
    }

    pub fn buka(&self, rapat: &[u8], pemilik: Uuid, uji: bool) -> anyhow::Result<Akun> {
        let kunci = self.brankas.buka(rapat, pemilik.as_bytes())?;
        Ok(Akun {
            kunci: String::from_utf8(kunci)?.into(),
            uji,
        })
    }

    fn asal(&self, bagian: &str, uji: bool) -> String {
        let sandbox = if uji { "sandbox." } else { "" };
        match &self.tiruan {
            Some(t) => format!("{t}/{sandbox}{bagian}"),
            None => format!("https://{bagian}.{sandbox}midtrans.com"),
        }
    }

    /// Kode menurut Midtrans dan isinya. Kode di isi lebih dipercaya daripada
    /// kode HTTP, karena galatnya bisa dikirim dengan HTTP 200.
    async fn kirim(
        &self,
        akun: &Akun,
        cara: Method,
        alamat: String,
        isi: Option<Value>,
        kabar: bool,
    ) -> Result<(u16, Value), Gagal> {
        let mut minta = self
            .klien
            .request(cara, alamat)
            .basic_auth(&*akun.kunci, Some(""))
            .header(ACCEPT, "application/json");
        if let Some(isi) = isi {
            minta = minta
                .header(CONTENT_TYPE, "application/json")
                .body(isi.to_string());
        }
        if kabar {
            minta = minta.header(
                "X-Override-Notification",
                format!("{}/api/v1/midtrans/kabar", self.web),
            );
        }
        // Alamatnya memuat ID pesanan, tidak pernah kuncinya.
        let jawab = minta.send().await.context("tidak bisa dihubungi")?;
        let http = jawab.status().as_u16();
        let teks = jawab.text().await.context("jawaban terputus")?;
        let isi: Value = serde_json::from_str(&teks).unwrap_or(Value::Null);
        let kode = isi["status_code"]
            .as_str()
            .and_then(|k| k.parse().ok())
            .unwrap_or(http);
        match kode {
            401 => Err(Gagal::KunciDitolak),
            _ if http >= 500 || kode >= 500 => {
                Err(anyhow!("kode {kode} dengan HTTP {http}").into())
            }
            _ if isi.is_null() => Err(anyhow!("jawaban HTTP {http} bukan JSON").into()),
            _ => Ok((kode, isi)),
        }
    }

    /// Cari tahu lingkungan server key ini dengan menanyakan pesanan yang tidak ada.
    pub async fn kenali(&self, kunci: &str) -> Result<Akun, Gagal> {
        for uji in [false, true] {
            let akun = Akun {
                kunci: kunci.into(),
                uji,
            };
            match self.keadaan(&akun, Uuid::new_v4()).await {
                Ok(_) => return Ok(akun),
                Err(Gagal::KunciDitolak) => {}
                Err(lain) => return Err(lain),
            }
        }
        Err(Gagal::KunciDitolak)
    }

    /// Siapkan halaman bayar. Hasilnya alamat halamannya di Midtrans.
    pub async fn siapkan(&self, akun: &Akun, p: &Pesanan<'_>) -> Result<String, Gagal> {
        let keterangan: String = p.keterangan.chars().take(50).collect();
        let isi = json!({
            "transaction_details": { "order_id": p.id, "gross_amount": p.jumlah },
            "item_details": [{ "id": "sewa", "price": p.jumlah, "quantity": 1, "name": keterangan }],
            "enabled_payments": CARA,
            "expiry": { "start_time": keadaan::waktu_midtrans(p.mulai), "unit": "hour", "duration": UMUR_JAM },
            "callbacks": { "finish": format!("{}{}", self.web, p.kembali_ke) },
        });
        let alamat = format!("{}/snap/v1/transactions", self.asal("app", akun.uji));
        let (kode, isi) = self
            .kirim(akun, Method::POST, alamat, Some(isi), true)
            .await?;
        match isi["redirect_url"].as_str() {
            Some(url) if (200..300).contains(&kode) => {
                // Penghuni dikirim ke sana, jadi hanya domain Midtrans yang diterima.
                if self.tiruan.is_none()
                    && !url.starts_with(&format!("{}/", self.asal("app", akun.uji)))
                {
                    return Err(anyhow!("alamat halaman bayarnya bukan milik Midtrans").into());
                }
                Ok(url.to_owned())
            }
            _ => Err(Gagal::Ditolak(pesan(&isi))),
        }
    }

    /// Keadaan pesanan menurut Midtrans saat ini. Ini satu-satunya sumber
    /// kebenaran tentang uang yang masuk.
    pub async fn keadaan(&self, akun: &Akun, id: Uuid) -> Result<Keadaan, Gagal> {
        let alamat = format!("{}/v2/{id}/status", self.asal("api", akun.uji));
        let (kode, isi) = self.kirim(akun, Method::GET, alamat, None, false).await?;
        if kode == 404 {
            return Ok(Keadaan::BelumAda);
        }
        if isi["order_id"].as_str() != Some(id.to_string().as_str()) {
            return Err(anyhow!("jawabannya untuk pesanan lain, kode {kode}").into());
        }
        Ok(Keadaan::baca(&isi)?)
    }

    /// Tutup pesanan yang belum dibayar. Yang belum memilih cara bayar belum ada
    /// di Midtrans, jadi tidak bisa ditutup dari sini.
    pub async fn batalkan(&self, akun: &Akun, id: Uuid) -> Result<(), Gagal> {
        let alamat = format!("{}/v2/{id}/cancel", self.asal("api", akun.uji));
        let (kode, isi) = self.kirim(akun, Method::POST, alamat, None, false).await?;
        match kode {
            200 | 404 => Ok(()),
            _ => Err(Gagal::Ditolak(pesan(&isi))),
        }
    }

    /// Aman diulang dengan `kunci` yang sama.
    pub async fn kembalikan(
        &self,
        akun: &Akun,
        id: Uuid,
        kunci: &str,
        jumlah: i64,
        alasan: &str,
    ) -> Result<(), Gagal> {
        let alamat = format!("{}/v2/{id}/refund", self.asal("api", akun.uji));
        let isi = json!({ "refund_key": kunci, "amount": jumlah, "reason": alasan });
        let (kode, isi) = self
            .kirim(akun, Method::POST, alamat, Some(isi), false)
            .await?;
        match kode {
            200 => Ok(()),
            // Kuncinya sudah pernah dipakai. Hasilnya dilihat dari keadaannya.
            406 => Err(anyhow!("pengembalian dengan kunci ini sudah pernah dikirim").into()),
            _ => Err(Gagal::Ditolak(pesan(&isi))),
        }
    }

    pub fn tanda_sah(akun: &Akun, kabar: &Value) -> bool {
        let isi = |nama: &str| kabar[nama].as_str().unwrap_or_default();
        let bahan = [
            isi("order_id"),
            isi("status_code"),
            isi("gross_amount"),
            &akun.kunci,
        ]
        .concat();
        let benar: String = digest(&SHA512, bahan.as_bytes())
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        benar
            .as_bytes()
            .ct_eq(isi("signature_key").as_bytes())
            .into()
    }
}

fn pesan(isi: &Value) -> String {
    let teks = isi["error_messages"][0]
        .as_str()
        .or(isi["status_message"].as_str())
        .unwrap_or("tanpa keterangan");
    teks.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KUNCI: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn hanya_tanda_tangan_yang_benar_diterima() {
        let akun = Akun {
            kunci: "rahasia".into(),
            uji: true,
        };
        // echo -n "a-1200100000.00rahasia" | shasum -a 512
        let mut kabar = json!({
            "order_id": "a-1", "status_code": "200", "gross_amount": "100000.00",
            "signature_key": "8cfe4f730c6be1b74cdc8d0db19a6b529e7cf4c6b402ed6de560900d279415b32cbaf26d37def7407669f9ce32e441371930a0a6a8f9556da5e39dd987fc7ad4",
        });
        assert!(Midtrans::tanda_sah(&akun, &kabar));
        for (nama, isi) in [
            ("gross_amount", "1.00"),
            ("order_id", "a-2"),
            ("signature_key", ""),
        ] {
            let asli = kabar[nama].clone();
            kabar[nama] = json!(isi);
            assert!(!Midtrans::tanda_sah(&akun, &kabar), "{nama}");
            kabar[nama] = asli;
        }
        assert!(!Midtrans::tanda_sah(&akun, &Value::Null));
    }

    #[test]
    fn alamat_mengikuti_lingkungannya() {
        let m = Midtrans::baru(KUNCI, "https://contoh.test", None).expect("midtrans");
        assert_eq!(m.asal("app", false), "https://app.midtrans.com");
        assert_eq!(m.asal("api", true), "https://api.sandbox.midtrans.com");
    }

    #[test]
    fn kunci_tersimpan_hanya_bisa_dibuka_pemiliknya() {
        let m = Midtrans::baru(KUNCI, "", None).expect("midtrans");
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let rapat = m.kunci_rapat("Mid-server-contoh", a).expect("rapat");
        assert!(!rapat.windows(6).any(|w| w == b"server"));
        assert_eq!(
            &*m.buka(&rapat, a, false).expect("buka").kunci,
            "Mid-server-contoh"
        );
        assert!(m.buka(&rapat, b, false).is_err());
        let lain = Midtrans::baru(&KUNCI.replace('0', "f"), "", None).expect("midtrans");
        assert!(lain.buka(&rapat, a, false).is_err());
        assert!(Midtrans::baru("pendek", "", None).is_err());
    }
}
