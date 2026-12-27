//! Pengganti Midtrans. Uangnya "dibayar" dengan mengubah keadaan pesanannya.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Bytes,
    http::{HeaderMap, StatusCode, Uri, header::AUTHORIZATION},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use kos_bayar::Midtrans;
use ring::digest::{SHA512, digest};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Jawaban, Uji};

pub const KUNCI: &str = "Mid-server-asli-1234";
pub const KUNCI_UJI: &str = "SB-Mid-server-uji-5678";
const RAHASIA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Isi {
    /// Keadaan setiap pesanan yang sudah memilih cara bayar.
    pesanan: HashMap<String, Value>,
    terima: Vec<(String, Value, HeaderMap)>,
    /// Kunci yang tidak diterima lagi.
    dicabut: Vec<String>,
    /// Kode HTTP untuk semua permintaan, untuk menguji gangguan.
    mati: Option<u16>,
    /// Akunnya belum aktif, jadi pesanan baru ditolak.
    belum_aktif: bool,
    /// Kode untuk pengembalian berikutnya.
    tolak_kembali: Option<u16>,
}

#[derive(Clone)]
pub struct MidtransTiruan(Arc<Mutex<Isi>>);

fn layani(isi: &Mutex<Isi>, uri: &Uri, header: &HeaderMap, kiriman: &[u8]) -> (u16, Value) {
    let mut isi = isi.lock().expect("midtrans");
    let kiriman: Value = serde_json::from_slice(kiriman).unwrap_or(Value::Null);
    let path = uri.path().to_owned();
    isi.terima
        .push((path.clone(), kiriman.clone(), header.clone()));
    if let Some(kode) = isi.mati {
        return (kode, json!({"status_code": kode.to_string()}));
    }
    let masuk = header[AUTHORIZATION].to_str().expect("teks");
    let masuk = masuk.strip_prefix("Basic ").expect("Basic");
    let kunci = String::from_utf8(STANDARD.decode(masuk).expect("base64")).expect("teks");
    let kunci = kunci.strip_suffix(':').expect("tanpa kata sandi");
    let benar = if path.contains("/sandbox.") {
        KUNCI_UJI
    } else {
        KUNCI
    };
    // "ganti" adalah server key baru dari akun yang sama.
    let dikenal = kunci == benar || kunci == format!("{benar}-ganti");
    if !dikenal || isi.dicabut.iter().any(|k| k == kunci) {
        return (
            401,
            json!({"status_code": "401", "status_message": "Unknown Merchant"}),
        );
    }
    if path.ends_with("/snap/v1/transactions") {
        if isi.belum_aktif {
            let pesan = json!({"error_messages": ["No payment channels available"]});
            return (400, pesan);
        }
        let id = kiriman["transaction_details"]["order_id"]
            .as_str()
            .expect("order_id");
        return (
            201,
            json!({"token": id, "redirect_url": format!("http://bayar.test/{id}")}),
        );
    }
    let bagian: Vec<&str> = path.rsplit('/').take(2).collect();
    let (apa, id) = (bagian[0], bagian[1]);
    let Some(p) = isi.pesanan.get(id).cloned() else {
        return (
            200,
            json!({"status_code": "404", "status_message": "Transaction doesn't exist."}),
        );
    };
    match apa {
        "status" => (200, p),
        "cancel" if p["transaction_status"] == "pending" => {
            isi.pesanan.get_mut(id).expect("ada")["transaction_status"] = json!("cancel");
            (200, json!({"status_code": "200"}))
        }
        "refund" if isi.tolak_kembali.is_some() => {
            let kode = isi.tolak_kembali.take().expect("kode");
            (
                kode,
                json!({"status_code": kode.to_string(), "status_message": "ditolak"}),
            )
        }
        "refund" => {
            let p = isi.pesanan.get_mut(id).expect("ada");
            tambah_kembali(
                p,
                &kiriman["refund_key"],
                kiriman["amount"].as_i64().expect("jumlah"),
            );
            (200, json!({"status_code": "200"}))
        }
        _ => (
            200,
            json!({"status_code": "412", "status_message": "tidak bisa diubah"}),
        ),
    }
}

fn tambah_kembali(p: &mut Value, kunci: &Value, jumlah: i64) {
    let mut baru = json!({
        "refund_chargeback_id": 1, "refund_amount": format!("{jumlah}.00"),
        "created_at": "2026-12-27 10:00:00",
    });
    if !kunci.is_null() {
        baru["refund_key"] = kunci.clone();
    }
    p["transaction_status"] = json!("partial_refund");
    if p["refunds"].is_null() {
        p["refunds"] = json!([]);
    }
    p["refunds"].as_array_mut().expect("daftar").push(baru);
}

impl MidtransTiruan {
    /// Sambungkan aplikasi uji ke server tiruan ini.
    pub fn pasang(u: &mut Uji) -> Self {
        let isi: Arc<Mutex<Isi>> = Arc::default();
        let milik = isi.clone();
        let rute = Router::new().fallback(move |uri: Uri, header: HeaderMap, kiriman: Bytes| {
            let (kode, jawab) = layani(&milik, &uri, &header, &kiriman);
            async move { (StatusCode::from_u16(kode).expect("kode"), jawab.to_string()) }
        });
        let dengar = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        dengar.set_nonblocking(true).expect("tanpa blokir");
        let alamat = format!("http://{}", dengar.local_addr().expect("alamat"));
        let dengar = tokio::net::TcpListener::from_std(dengar).expect("pendengar");
        tokio::spawn(async move { axum::serve(dengar, rute).await });
        let m = Midtrans::baru(RAHASIA, "https://kos.test", Some(&alamat)).expect("midtrans");
        u.midtrans = Some(m);
        u.ganti_ai(None);
        Self(isi)
    }

    /// Ubah keadaan sebuah pesanan. Jumlahnya dalam rupiah.
    pub fn atur(&self, id: Uuid, status: &str, jumlah: i64, cara: &str) {
        let isi = json!({
            "order_id": id, "status_code": if status == "pending" { "201" } else { "200" },
            "transaction_status": status, "fraud_status": "accept", "currency": "IDR",
            "gross_amount": format!("{jumlah}.00"), "payment_type": cara,
            "va_numbers": [{"bank": "bca", "va_number": "1"}],
        });
        let mut m = self.0.lock().expect("midtrans");
        m.pesanan.insert(id.to_string(), isi);
    }

    pub fn ubah(&self, id: Uuid, ubah: impl FnOnce(&mut Value)) {
        let mut m = self.0.lock().expect("midtrans");
        ubah(m.pesanan.get_mut(&id.to_string()).expect("pesanan"));
    }

    /// Dikembalikan dari dasbor Midtrans, jadi tanpa kunci dari kita.
    pub fn kembalikan(&self, id: Uuid, jumlah: i64) {
        self.ubah(id, |p| tambah_kembali(p, &Value::Null, jumlah));
    }

    pub fn hapus(&self, id: Uuid) {
        let mut m = self.0.lock().expect("midtrans");
        m.pesanan.remove(&id.to_string());
    }

    pub fn cabut(&self, kunci: &str) {
        self.0.lock().expect("midtrans").dicabut.push(kunci.into());
    }

    pub fn mati(&self, kode: Option<u16>) {
        self.0.lock().expect("midtrans").mati = kode;
    }

    pub fn belum_aktif(&self) {
        self.0.lock().expect("midtrans").belum_aktif = true;
    }

    pub fn tolak_kembali(&self, kode: u16) {
        self.0.lock().expect("midtrans").tolak_kembali = Some(kode);
    }

    /// Permintaan sejak pemanggilan sebelumnya.
    pub fn terima(&self) -> Vec<(String, Value, HeaderMap)> {
        std::mem::take(&mut self.0.lock().expect("midtrans").terima)
    }
}

/// Kabar seperti yang dikirim Midtrans, ditandatangani dengan `kunci`.
pub fn kabar(id: Uuid, status: &str, jumlah: i64, kunci: &str) -> Value {
    let jumlah = format!("{jumlah}.00");
    let tanda = digest(&SHA512, format!("{id}200{jumlah}{kunci}").as_bytes());
    let tanda: String = tanda.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    json!({
        "order_id": id, "status_code": "200", "gross_amount": jumlah,
        "transaction_status": status, "fraud_status": "accept", "signature_key": tanda,
    })
}

impl Uji {
    pub async fn kabar_midtrans(&self, isi: Value) -> Jawaban {
        self.kirim("", "POST", "/midtrans/kabar", isi).await
    }

    /// Ganti akun Midtrans sebuah kos langsung di database.
    pub async fn pasang_midtrans(&self, organisasi: Uuid, oleh: Uuid, uji: bool) -> Uuid {
        let id = Uuid::now_v7();
        let m = self.midtrans.as_ref().expect("midtrans");
        let kunci = if uji { KUNCI_UJI } else { KUNCI };
        let rapat = m.kunci_rapat(kunci, id).expect("rapat");
        sqlx::query("UPDATE akun_midtrans SET dilepas_pada = now() WHERE organisasi_id = $1")
            .bind(organisasi)
            .execute(&self.pool)
            .await
            .expect("lepas");
        sqlx::query(
            "INSERT INTO akun_midtrans (id, organisasi_id, uji, kunci, akhiran, dibuat_oleh)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(organisasi)
        .bind(uji)
        .bind(rapat)
        .bind(&kunci[kunci.len() - 4..])
        .bind(oleh)
        .execute(&self.pool)
        .await
        .expect("akun");
        id
    }
}
