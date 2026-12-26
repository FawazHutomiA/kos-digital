#![allow(dead_code)]

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::SET_COOKIE},
};
use kos_api::{Aplikasi, aplikasi};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const SANDI: &str = "rahasia-untuk-uji";

pub struct Uji {
    pub pool: PgPool,
    app: Router,
}

#[derive(Debug)]
pub struct Jawaban {
    pub kode: StatusCode,
    pub isi: Value,
    pub cookie: Option<String>,
}

impl Jawaban {
    pub fn teks(&self, nama: &str) -> String {
        self.isi[nama]
            .as_str()
            .unwrap_or_else(|| panic!("tidak ada {nama} di {self:?}"))
            .to_owned()
    }

    #[track_caller]
    pub fn harus(self, kode: u16) -> Self {
        assert_eq!(self.kode.as_u16(), kode, "{self:?}");
        self
    }
}

impl Uji {
    pub fn baru(pool: PgPool) -> Self {
        let app = aplikasi(Aplikasi {
            pool: pool.clone(),
            rahasia_cron: None,
        });
        Self { pool, app }
    }

    /// `sesi` berisi pasangan nama dan isi cookie, atau kosong bila belum masuk.
    pub async fn kirim(&self, sesi: &str, metode: &str, path: &str, isi: Value) -> Jawaban {
        self.kirim_dari("", sesi, metode, path, isi).await
    }

    pub async fn kirim_dari(
        &self,
        ip: &str,
        sesi: &str,
        metode: &str,
        path: &str,
        isi: Value,
    ) -> Jawaban {
        let mut permintaan = Request::builder()
            .method(metode)
            .uri(format!("/api/v1{path}"))
            .header("content-type", "application/json")
            .header("cookie", sesi);
        if !ip.is_empty() {
            permintaan = permintaan.header("x-real-ip", ip);
        }
        let permintaan = permintaan
            .body(Body::from(isi.to_string()))
            .expect("permintaan sah");
        let respons = self
            .app
            .clone()
            .oneshot(permintaan)
            .await
            .expect("router tidak pernah gagal");
        assert_eq!(respons.headers()["cache-control"], "no-store");
        let cookie = respons.headers().get(SET_COOKIE).map(|c| {
            let c = c.to_str().expect("cookie berupa teks");
            for wajib in ["Path=/", "HttpOnly", "Secure", "SameSite=Lax"] {
                assert!(c.contains(wajib), "cookie tanpa {wajib}: {c}");
            }
            c.split(';').next().expect("isi cookie").to_owned()
        });
        let kode = respons.status();
        let isi = to_bytes(respons.into_body(), 1_000_000).await.expect("isi");
        Jawaban {
            kode,
            isi: serde_json::from_slice(&isi).unwrap_or(Value::Null),
            cookie,
        }
    }

    pub async fn get(&self, sesi: &str, path: &str) -> Jawaban {
        self.kirim(sesi, "GET", path, Value::Null).await
    }

    /// Daftar sebagai owner. Hasilnya sesi dan ID organisasinya.
    pub async fn owner(&self, email: &str, organisasi: &str) -> (String, Uuid) {
        let isi =
            json!({"nama": email, "email": email, "kata_sandi": SANDI, "organisasi": organisasi});
        let sesi = self
            .kirim("", "POST", "/auth/daftar", isi)
            .await
            .harus(204)
            .cookie
            .expect("langsung masuk");
        let saya = self.get(&sesi, "/auth/saya").await.harus(200);
        (sesi, id(&saya.isi["organisasi"][0]["id"]))
    }

    pub async fn masuk(&self, identitas: &str, sandi: &str) -> Jawaban {
        let isi = json!({"identitas": identitas, "kata_sandi": sandi});
        self.kirim("", "POST", "/auth/masuk", isi).await
    }

    /// Properti dengan satu lantai dan satu kamar bernomor 101.
    pub async fn properti(&self, sesi: &str, organisasi: Uuid, nama: &str) -> Uuid {
        let path = format!("/organisasi/{organisasi}/properti");
        let jawaban = self.kirim(sesi, "POST", &path, panduan(nama, 1, 1)).await;
        id(&jawaban.harus(201).isi["id"])
    }

    pub async fn undang(
        &self,
        sesi: &str,
        organisasi: Uuid,
        peran: &str,
        properti: &[Uuid],
    ) -> String {
        let path = format!("/organisasi/{organisasi}/undangan");
        let isi = json!({"peran": peran, "properti": properti});
        self.kirim(sesi, "POST", &path, isi)
            .await
            .harus(201)
            .teks("token")
    }

    pub async fn terima(&self, token: &str, identitas: &str) -> Jawaban {
        let isi =
            json!({"token": token, "nama": identitas, "identitas": identitas, "kata_sandi": SANDI});
        self.kirim("", "POST", "/undangan/terima", isi).await
    }

    /// ID keanggotaan orang dengan nama ini, menurut daftar yang dilihat owner.
    pub async fn anggota(&self, sesi: &str, organisasi: Uuid, nama: &str) -> Uuid {
        let daftar = self
            .get(sesi, &format!("/organisasi/{organisasi}/anggota"))
            .await
            .harus(200);
        let cocok = daftar
            .isi
            .as_array()
            .and_then(|d| d.iter().find(|a| a["nama"] == nama));
        id(&cocok.unwrap_or_else(|| panic!("{nama} tidak ada di {daftar:?}"))["id"])
    }
}

/// Isian panduan awal.
pub fn panduan(nama: &str, lantai: i16, per_lantai: i16) -> Value {
    json!({
        "nama": nama, "zona_waktu": "wib", "jumlah_lantai": lantai, "kamar_per_lantai": per_lantai,
        "lebar_cm": 300, "panjang_cm": 400, "harga": 1_000_000, "barang": ["kasur", "ac"],
    })
}

#[track_caller]
pub fn id(isi: &Value) -> Uuid {
    isi.as_str().and_then(|t| t.parse().ok()).expect("ID sah")
}
