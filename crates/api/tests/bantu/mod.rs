#![allow(dead_code)]

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::State,
    http::{Request, StatusCode, Uri, header::SET_COOKIE},
};
use kos_api::{Aplikasi, aplikasi};
use kos_berkas::Gudang;
use kos_kabar::Pengirim;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const SANDI: &str = "rahasia-untuk-uji";

/// Path dan isi semua pesan yang keluar dari server selama uji.
type Kiriman = Arc<Mutex<Vec<(String, Bytes)>>>;

/// Server tiruan untuk push dan email. Path `/hilang` dan `/penuh` menolak.
fn server_kiriman(kiriman: Kiriman) -> String {
    let terima = |State(k): State<Kiriman>, uri: Uri, isi: Bytes| async move {
        k.lock()
            .expect("kiriman")
            .push((uri.path().to_owned(), isi));
        match uri.path() {
            "/hilang" => StatusCode::GONE,
            "/penuh" => StatusCode::TOO_MANY_REQUESTS,
            _ => StatusCode::CREATED,
        }
    };
    let pendengar = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    pendengar.set_nonblocking(true).expect("tanpa menunggu");
    let asal = format!("http://{}", pendengar.local_addr().expect("alamat"));
    let pendengar = tokio::net::TcpListener::from_std(pendengar).expect("pendengar");
    let app = Router::new().fallback(terima).with_state(kiriman);
    tokio::spawn(async move { axum::serve(pendengar, app).await });
    asal
}

pub struct Uji {
    kiriman: Kiriman,
    /// Alamat server tiruan penerima push.
    pub asal_push: String,
    pub pengirim: Pengirim,
    pub pool: PgPool,
    /// Tempat bukti transfer selama uji. Folder sementara yang dihapus di akhir.
    pub gudang: Gudang,
    folder: PathBuf,
    app: Router,
}

impl Drop for Uji {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

/// Berkas PNG terkecil yang lolos pemeriksaan jenis.
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nuji";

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
        let folder = std::env::temp_dir().join(format!("kos-uji-{}", Uuid::new_v4()));
        let gudang = Gudang::Folder(folder.clone());
        let kiriman = Kiriman::default();
        let asal_push = server_kiriman(kiriman.clone());
        let pengirim = Pengirim::tiruan(&asal_push).expect("pengirim");
        let app = aplikasi(Aplikasi {
            pool: pool.clone(),
            gudang: gudang.clone(),
            pengirim: pengirim.clone(),
            database: None,
            rahasia_cron: None,
        });
        Self {
            kiriman,
            asal_push,
            pengirim,
            pool,
            gudang,
            folder,
            app,
        }
    }

    /// Path dan isi pesan yang keluar sejak pemanggilan sebelumnya.
    pub fn kiriman(&self) -> Vec<(String, Bytes)> {
        std::mem::take(&mut self.kiriman.lock().expect("kiriman"))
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
        let isi = to_bytes(respons.into_body(), 5_000_000).await.expect("isi");
        Jawaban {
            kode,
            isi: serde_json::from_slice(&isi).unwrap_or(Value::Null),
            cookie,
        }
    }

    /// Unggah berkas apa adanya.
    pub async fn unggah(&self, sesi: &str, path: &str, isi: &[u8]) -> Jawaban {
        let permintaan = Request::post(format!("/api/v1{path}"))
            .header("content-type", "application/octet-stream")
            .header("cookie", sesi)
            .body(Body::from(isi.to_vec()))
            .expect("permintaan sah");
        let respons = self.app.clone().oneshot(permintaan).await.expect("router");
        let kode = respons.status();
        let isi = to_bytes(respons.into_body(), 5_000_000).await.expect("isi");
        Jawaban {
            kode,
            isi: serde_json::from_slice(&isi).unwrap_or(Value::Null),
            cookie: None,
        }
    }

    /// Kode, jenis, dan isi sebuah berkas.
    pub async fn unduh(&self, sesi: &str, path: &str) -> (u16, String, Vec<u8>) {
        let permintaan = Request::get(format!("/api/v1{path}"))
            .header("cookie", sesi)
            .body(Body::empty())
            .expect("permintaan sah");
        let respons = self.app.clone().oneshot(permintaan).await.expect("router");
        let header = respons.headers();
        assert_eq!(header["cache-control"], "no-store");
        let jenis = header["content-type"].to_str().expect("teks").to_owned();
        let kode = respons.status().as_u16();
        if kode == 200 {
            assert_eq!(header["x-content-type-options"], "nosniff");
        }
        let isi = to_bytes(respons.into_body(), 5_000_000).await.expect("isi");
        (kode, jenis, isi.to_vec())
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

    /// Kontrak untuk orang baru di kamar pertama properti ini.
    pub async fn kontrak(&self, owner: &str, organisasi: Uuid, properti: Uuid) -> Uuid {
        let pangkal = format!("/organisasi/{organisasi}");
        let path = format!("{pangkal}/properti/{properti}");
        let bangunan = self.get(owner, &path).await.harus(200);
        let kamar = id(&bangunan.isi["kamar"][0]["id"]);
        let path = format!("{pangkal}/kontrak");
        let isi = kontrak(kamar, "2026-01-31");
        id(&self.kirim(owner, "POST", &path, isi).await.harus(201).isi["id"])
    }

    /// Seperti `kontrak`, langsung dengan akun penghuninya.
    pub async fn penghuni(
        &self,
        owner: &str,
        organisasi: Uuid,
        properti: Uuid,
        hp: &str,
    ) -> String {
        let kontrak = self.kontrak(owner, organisasi, properti).await;
        let token = self.undang_penghuni(owner, organisasi, kontrak).await;
        let masuk = self.terima(&token, hp).await.harus(204);
        masuk.cookie.expect("masuk")
    }

    pub async fn undang_penghuni(&self, sesi: &str, organisasi: Uuid, kontrak: Uuid) -> String {
        let pangkal = format!("/organisasi/{organisasi}");
        let k = self
            .get(sesi, &format!("{pangkal}/kontrak/{kontrak}"))
            .await;
        let penghuni = id(&k.harus(200).isi["penghuni"]);
        let path = format!("{pangkal}/penghuni/{penghuni}/undangan");
        self.kirim(sesi, "POST", &path, Value::Null)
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

/// Isian kontrak untuk orang baru, dengan harga kamar dan tanpa batas waktu.
pub fn kontrak(kamar: Uuid, mulai: &str) -> Value {
    json!({
        "kamar": kamar, "penghuni": null,
        "data_penghuni": {"nama": "Sari", "nomor_hp": "0812 3456 7890", "wali": null},
        "setuju_data": true, "mulai": mulai, "sampai": null, "periode_bulan": 1,
        "tanggal_tagih": null, "harga": null, "jaminan": 500_000,
    })
}

#[track_caller]
pub fn id(isi: &Value) -> Uuid {
    isi.as_str().and_then(|t| t.parse().ok()).expect("ID sah")
}
