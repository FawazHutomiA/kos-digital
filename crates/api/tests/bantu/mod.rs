#![allow(dead_code)]

pub mod contoh;
pub mod midtrans;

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
use jiff::Timestamp;
use kos_ai::Gemini;
use kos_api::{Aplikasi, aplikasi, totp};
use kos_bayar::Midtrans;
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
    pub midtrans: Option<Midtrans>,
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
        Self::dengan_ai(pool, None)
    }

    pub fn dengan_ai(pool: PgPool, ai: Option<Gemini>) -> Self {
        let folder = std::env::temp_dir().join(format!("kos-uji-{}", Uuid::new_v4()));
        let gudang = Gudang::Folder(folder.clone());
        let kiriman = Kiriman::default();
        let asal_push = server_kiriman(kiriman.clone());
        let pengirim = Pengirim::tiruan(&asal_push).expect("pengirim");
        let mut uji = Self {
            kiriman,
            asal_push,
            pengirim,
            pool,
            gudang,
            midtrans: None,
            folder,
            app: Router::new(),
        };
        uji.ganti_ai(ai);
        uji
    }

    pub fn ganti_ai(&mut self, ai: Option<Gemini>) {
        self.app = aplikasi(Aplikasi {
            pool: self.pool.clone(),
            gudang: self.gudang.clone(),
            pengirim: self.pengirim.clone(),
            ai,
            midtrans: self.midtrans.clone(),
            database: None,
            rahasia_cron: None,
        });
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
        let simpan = respons.headers()["cache-control"].to_str();
        assert!(simpan.is_ok_and(|s| s.starts_with("no-store")));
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

    /// Kode autentikator yang berlaku sekarang untuk akun di sesi ini. Kode yang
    /// sudah dipakai dianggap belum, supaya uji tidak menunggu 30 detik.
    pub async fn kode(&self, akun: Uuid) -> String {
        let rahasia: Vec<u8> = sqlx::query_scalar(
            "UPDATE dua_langkah SET langkah_terakhir = 0 WHERE pengguna_id = $1 RETURNING rahasia",
        )
        .bind(akun)
        .fetch_one(&self.pool)
        .await
        .expect("rahasia");
        totp::kode(&rahasia, totp::langkah(Timestamp::now().as_second()))
    }

    /// Nyalakan verifikasi dua langkah. Hasilnya kode cadangannya.
    pub async fn dua_langkah(&self, sesi: &str) -> Vec<String> {
        let akun = self.get(sesi, "/auth/saya").await.harus(200);
        let isi = json!({"kata_sandi": SANDI});
        self.kirim(sesi, "POST", "/akun/dua-langkah", isi)
            .await
            .harus(200);
        let isi = json!({"kode": self.kode(id(&akun.isi["id"])).await});
        let jawaban = self
            .kirim(sesi, "POST", "/akun/dua-langkah/aktifkan", isi)
            .await
            .harus(200);
        let kode = jawaban.isi["kode"].as_array().expect("kode cadangan");
        kode.iter()
            .map(|k| k.as_str().expect("teks").to_owned())
            .collect()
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

// ── Gemini tiruan ───────────────────────────────────────────────────────────

/// Satu langkah model yang berisi teks.
pub fn jawaban_ai(teks: &str) -> Value {
    json!({"type": "model_output", "content": [{"type": "text", "text": teks}]})
}

pub fn panggil_alat(nama: &str, isian: Value) -> Value {
    json!({"type": "function_call", "id": Uuid::new_v4(), "name": nama, "arguments": isian})
}

/// Server yang menjawab seperti Gemini dan mengingat semua yang diterimanya.
pub struct GeminiTiruan {
    alamat: String,
    terima: Arc<Mutex<Vec<Value>>>,
}

impl GeminiTiruan {
    /// `otak` menerima isi permintaan dan mengembalikan langkah berikutnya.
    pub fn baru(otak: impl Fn(&Value) -> Vec<Value> + Send + Sync + 'static) -> Self {
        let terima = Arc::new(Mutex::new(Vec::new()));
        let catat = terima.clone();
        let otak = Arc::new(otak);
        let rute = Router::new().fallback(move |isi: Bytes| {
            let (catat, otak) = (catat.clone(), otak.clone());
            async move {
                let isi: Value = serde_json::from_slice(&isi).expect("json");
                let langkah = otak(&isi);
                catat.lock().expect("kunci").push(isi);
                let memanggil = langkah.iter().any(|l| l["type"] == "function_call");
                let status = if memanggil { "requires_action" } else { "completed" };
                let mut kirim = String::new();
                for (i, l) in langkah.iter().enumerate() {
                    let mulai = json!({"event_type": "step.start", "index": i, "step": l});
                    kirim += &format!("event: step.start\ndata: {mulai}\n\n");
                }
                let akhir = json!({"event_type": "interaction.completed", "interaction": {
                    "status": status,
                    "usage": {"total_tokens": 1200, "total_input_tokens": 1000, "total_output_tokens": 200},
                }});
                kirim + &format!("event: interaction.completed\ndata: {akhir}\n\n")
            }
        });
        let dengar = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        dengar.set_nonblocking(true).expect("tanpa blokir");
        let alamat = format!("http://{}/", dengar.local_addr().expect("alamat"));
        let dengar = tokio::net::TcpListener::from_std(dengar).expect("pendengar");
        tokio::spawn(async move { axum::serve(dengar, rute).await });
        Self { alamat, terima }
    }

    pub fn klien(&self) -> Gemini {
        Gemini::baru("kunci-uji", "gemini-3.8-flash", &self.alamat).expect("klien")
    }

    /// Permintaan sejak pemanggilan sebelumnya.
    pub fn terima(&self) -> Vec<Value> {
        std::mem::take(&mut self.terima.lock().expect("kunci"))
    }
}

impl Uji {
    pub async fn nyalakan_ai(&self, owner: &str, organisasi: Uuid) {
        let path = format!("/organisasi/{organisasi}/ai");
        let isi = json!({"aktif": true, "setuju": true});
        self.kirim(owner, "PUT", &path, isi).await.harus(204);
    }

    /// Bertanya, lalu menutup halamannya sebelum ada jawaban.
    pub async fn tanya_lalu_pergi(&self, sesi: &str, organisasi: Uuid) {
        let isi = json!({"pertanyaan": "Halo", "riwayat": []});
        let permintaan = Request::post(format!("/api/v1/organisasi/{organisasi}/ai/tanya"))
            .header("content-type", "application/json")
            .header("cookie", sesi)
            .body(Body::from(isi.to_string()))
            .expect("permintaan sah");
        let respons = self.app.clone().oneshot(permintaan).await.expect("router");
        assert_eq!(respons.status(), 200);
    }

    /// Semua kiriman di aliran jawabannya.
    pub async fn tanya(&self, sesi: &str, organisasi: Uuid, isi: Value) -> Vec<Value> {
        let permintaan = Request::post(format!("/api/v1/organisasi/{organisasi}/ai/tanya"))
            .header("content-type", "application/json")
            .header("cookie", sesi)
            .body(Body::from(isi.to_string()))
            .expect("permintaan sah");
        let respons = self.app.clone().oneshot(permintaan).await.expect("router");
        assert_eq!(respons.headers()["content-type"], "text/event-stream");
        assert_eq!(respons.headers()["cache-control"], "no-store, no-transform");
        let isi = to_bytes(respons.into_body(), 5_000_000).await.expect("isi");
        let isi = String::from_utf8(isi.to_vec()).expect("UTF-8");
        isi.lines()
            .filter_map(|b| b.strip_prefix("data: "))
            .map(|b| serde_json::from_str(b).expect("kiriman"))
            .collect()
    }
}
