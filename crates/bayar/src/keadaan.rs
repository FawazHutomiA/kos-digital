//! Membaca jawaban Midtrans tentang satu pesanan.

use anyhow::{Context, bail, ensure};
use jiff::{Timestamp, civil::DateTime, tz};
use serde_json::Value;

/// Semua waktu Midtrans memakai GMT+7.
const ZONA: tz::Offset = tz::offset(7);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keadaan {
    /// Penghuni belum memilih cara bayar, atau pesanannya memang tidak ada.
    BelumAda,
    Menunggu,
    Lunas(Lunas),
    Kedaluwarsa,
    Batal,
    Gagal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lunas {
    pub jumlah: i64,
    /// Kosong bila Midtrans tidak menyebutnya.
    pub waktu: Option<Timestamp>,
    /// Misalnya "QRIS" atau "VA BCA".
    pub cara: String,
    /// Midtrans bisa mengirim uangnya kembali ke pembayar.
    pub bisa_kembali: bool,
    pub kembali: Vec<Kembali>,
}

/// Uang yang sudah dikembalikan menurut Midtrans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kembali {
    /// `refund_key` dari kita, atau ID Midtrans bila dibuat dari dasbornya.
    pub kunci: String,
    pub jumlah: i64,
    pub waktu: Option<Timestamp>,
}

pub fn waktu_midtrans(t: Timestamp) -> String {
    ZONA.to_datetime(t)
        .strftime("%Y-%m-%d %H:%M:%S +0700")
        .to_string()
}

fn waktu(isi: &Value) -> Option<Timestamp> {
    let teks = isi.as_str()?.get(..19)?;
    let lokal: DateTime = teks.replace(' ', "T").parse().ok()?;
    ZONA.to_timestamp(lokal).ok()
}

/// "100000.00" menjadi 100000. Rupiah tidak pernah punya sen.
fn rupiah(isi: &Value) -> anyhow::Result<i64> {
    let teks = match isi {
        Value::String(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        _ => bail!("jumlah tidak disebut"),
    };
    let (bulat, sen) = teks.split_once('.').unwrap_or((&teks, ""));
    ensure!(sen.bytes().all(|b| b == b'0'), "jumlah {teks} memakai sen");
    bulat.parse().with_context(|| format!("jumlah {teks}"))
}

/// Nama cara bayarnya, dan apakah uangnya bisa dikembalikan lewat Midtrans.
fn cara(isi: &Value) -> (String, bool) {
    let bank = isi["va_numbers"][0]["bank"]
        .as_str()
        .or(isi["bank"].as_str());
    match isi["payment_type"].as_str().unwrap_or_default() {
        "qris" => ("QRIS".into(), true),
        "gopay" => ("GoPay".into(), true),
        "shopeepay" => ("ShopeePay".into(), true),
        "echannel" => ("VA Mandiri".into(), false),
        "bank_transfer" => match bank {
            Some(b) if b.len() <= 20 => (format!("VA {}", b.to_uppercase()), false),
            _ if isi["permata_va_number"].is_string() => ("VA Permata".into(), false),
            _ => ("Virtual account".into(), false),
        },
        _ => ("Online".into(), false),
    }
}

impl Keadaan {
    pub fn baca(isi: &Value) -> anyhow::Result<Self> {
        let status = isi["transaction_status"].as_str().unwrap_or_default();
        let curang = isi["fraud_status"].as_str().is_some_and(|f| f != "accept");
        Ok(match status {
            "pending" | "authorize" => Self::Menunggu,
            // Masih ditahan pemeriksaan Midtrans, jadi belum dianggap masuk.
            "capture" | "settlement" if curang => Self::Menunggu,
            "capture" | "settlement" | "refund" | "partial_refund" => {
                ensure!(
                    isi["currency"].as_str().is_none_or(|m| m == "IDR"),
                    "mata uangnya bukan rupiah"
                );
                let (cara, bisa_kembali) = cara(isi);
                Self::Lunas(Lunas {
                    jumlah: rupiah(&isi["gross_amount"])?,
                    waktu: waktu(&isi["settlement_time"]),
                    cara,
                    bisa_kembali,
                    kembali: kembali(isi)?,
                })
            }
            "expire" => Self::Kedaluwarsa,
            "cancel" => Self::Batal,
            "deny" | "failure" => Self::Gagal,
            lain => bail!("status {lain:?} tidak dikenal"),
        })
    }
}

fn kembali(isi: &Value) -> anyhow::Result<Vec<Kembali>> {
    let mut semua = Vec::new();
    for (i, r) in isi["refunds"].as_array().into_iter().flatten().enumerate() {
        let id = match &r["refund_chargeback_id"] {
            Value::Number(n) => n.to_string(),
            Value::String(t) => t.clone(),
            _ => format!("urutan-{i}"),
        };
        semua.push(Kembali {
            kunci: match r["refund_key"].as_str() {
                Some(k) if (1..=100).contains(&k.len()) => k.to_owned(),
                _ => format!("midtrans-{id}").chars().take(100).collect(),
            },
            jumlah: rupiah(&r["refund_amount"])?,
            waktu: waktu(&r["created_at"]),
        });
    }
    // Dikembalikan, tetapi rinciannya tidak disebut.
    if semua.is_empty() && !isi["refund_amount"].is_null() {
        let jumlah = rupiah(&isi["refund_amount"])?;
        if jumlah > 0 {
            semua.push(Kembali {
                kunci: "midtrans".into(),
                jumlah,
                waktu: None,
            });
        }
    }
    Ok(semua)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hanya_uang_yang_benar_benar_masuk_dianggap_lunas() {
        let baca = |status: &str, curang: &str| {
            Keadaan::baca(&json!({
                "transaction_status": status, "fraud_status": curang, "gross_amount": "1500000.00",
                "currency": "IDR", "payment_type": "qris", "settlement_time": "2026-12-27 06:30:00",
            }))
        };
        let Ok(Keadaan::Lunas(l)) = baca("settlement", "accept") else {
            panic!("harus lunas");
        };
        assert_eq!(
            (l.jumlah, l.cara.as_str(), l.bisa_kembali),
            (1_500_000, "QRIS", true)
        );
        let waktu = l.waktu.expect("waktu").to_string();
        assert_eq!(waktu, "2026-12-26T23:30:00Z");
        assert_eq!(
            baca("settlement", "challenge").ok(),
            Some(Keadaan::Menunggu)
        );
        assert_eq!(baca("pending", "accept").ok(), Some(Keadaan::Menunggu));
        assert_eq!(baca("expire", "accept").ok(), Some(Keadaan::Kedaluwarsa));
        assert_eq!(baca("deny", "accept").ok(), Some(Keadaan::Gagal));
        assert!(baca("sesuatu", "accept").is_err());
        assert!(baca("", "accept").is_err());
    }

    #[test]
    fn jumlah_dibaca_tanpa_pembulatan() {
        assert_eq!(rupiah(&json!("100000.00")).ok(), Some(100_000));
        assert_eq!(rupiah(&json!(5000)).ok(), Some(5000));
        for salah in [json!("100.50"), json!("seribu"), json!(null), json!("")] {
            assert!(rupiah(&salah).is_err(), "{salah}");
        }
    }

    #[test]
    fn pengembalian_dari_dasbor_tetap_punya_kunci() {
        let isi = json!({
            "transaction_status": "partial_refund", "gross_amount": "100000.00",
            "payment_type": "bank_transfer", "va_numbers": [{"bank": "bca", "va_number": "1"}],
            "refund_amount": "30000.00", "refunds": [
                {"refund_chargeback_id": 7, "refund_amount": "10000.00", "created_at": "2026-12-27 10:00:00"},
                {"refund_chargeback_id": 8, "refund_amount": "20000.00", "refund_key": "k-1"},
            ],
        });
        let Ok(Keadaan::Lunas(l)) = Keadaan::baca(&isi) else {
            panic!("harus lunas");
        };
        assert_eq!((l.cara.as_str(), l.bisa_kembali), ("VA BCA", false));
        let isi: Vec<_> = l
            .kembali
            .iter()
            .map(|k| (k.kunci.as_str(), k.jumlah))
            .collect();
        assert_eq!(isi, [("midtrans-7", 10_000), ("k-1", 20_000)]);
    }

    #[test]
    fn waktu_dikirim_dalam_gmt7() {
        let t: Timestamp = "2026-12-27T18:00:00Z".parse().expect("waktu");
        assert_eq!(waktu_midtrans(t), "2026-12-28 01:00:00 +0700");
    }
}
