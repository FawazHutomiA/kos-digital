//! Siapa yang mengirim permintaan, dan apa haknya di sebuah organisasi.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, MatchedPath, Path, RawPathParams, Request},
    http::{
        HeaderMap, Method,
        header::{COOKIE, USER_AGENT},
        request::Parts,
    },
};
use kos_db::{
    akun::{self, Pengguna, UMUR_SESI_HARI},
    kontrak::Lingkup,
    langganan,
    ruang::Ruang,
};
use kos_domain::{
    akun::Peran,
    langganan::{Keadaan, Langganan, Laporan},
};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::{Aplikasi, Galat, langganan::hari_ini, rahasia};

/// Awalan `__Host-` membuat browser menolak cookie ini bila tidak lewat HTTPS
/// atau bila dibuat oleh subdomain lain.
const COOKIE_SESI: &str = "__Host-sesi";

pub fn cookie_baru(token: &str) -> String {
    let umur = i64::from(UMUR_SESI_HARI) * 24 * 60 * 60;
    format!("{COOKIE_SESI}={token}; Path=/; Max-Age={umur}; HttpOnly; Secure; SameSite=Lax")
}

pub fn cookie_hapus() -> String {
    format!("{COOKIE_SESI}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax")
}

fn token_dari(header: &HeaderMap) -> Option<&str> {
    header
        .get_all(COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|h| h.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find_map(|(nama, isi)| (nama == COOKIE_SESI && !isi.is_empty()).then_some(isi))
}

/// Alamat pengirim menurut Vercel. Kosong saat dijalankan di komputer sendiri.
pub fn alamat(header: &HeaderMap) -> Option<&str> {
    header.get("x-real-ip").and_then(|h| h.to_str().ok())
}

/// Nama perangkat yang cukup dikenali pemiliknya di daftar sesi.
pub fn perangkat(header: &HeaderMap) -> String {
    let ua = header
        .get(USER_AGENT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let pilih = |daftar: &[(&str, &'static str)]| {
        daftar
            .iter()
            .find(|(tanda, _)| ua.contains(tanda))
            .map(|(_, nama)| *nama)
    };
    // Urutan penting: Edge dan Opera juga menyebut Chrome, dan Chrome menyebut Safari.
    let browser = pilih(&[
        ("Edg", "Edge"),
        ("OPR", "Opera"),
        ("SamsungBrowser", "Samsung Internet"),
        ("Firefox", "Firefox"),
        ("FxiOS", "Firefox"),
        ("CriOS", "Chrome"),
        ("Chrome", "Chrome"),
        ("Safari", "Safari"),
    ]);
    let sistem = pilih(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS X", "Mac"),
        ("Linux", "Linux"),
    ]);
    match (browser, sistem) {
        (Some(b), Some(s)) => format!("{b} di {s}"),
        (Some(satu), None) | (None, Some(satu)) => satu.to_owned(),
        (None, None) => "Perangkat tidak dikenal".to_owned(),
    }
}

/// Pengguna dengan sesi yang masih berlaku.
pub struct Masuk {
    pub sesi: Uuid,
    /// Sesinya dibuka dengan verifikasi dua langkah.
    pub dua_langkah: bool,
    pub pengguna: Pengguna,
}

impl FromRequestParts<Aplikasi> for Masuk {
    type Rejection = Galat;

    async fn from_request_parts(bagian: &mut Parts, app: &Aplikasi) -> Result<Self, Galat> {
        let token = token_dari(&bagian.headers).ok_or(Galat::BelumMasuk)?;
        let s = akun::sesi(&app.pool, &rahasia::sidik(token))
            .await?
            .ok_or(Galat::BelumMasuk)?;
        Ok(Self {
            sesi: s.id,
            dua_langkah: s.dua_langkah,
            pengguna: s.pengguna,
        })
    }
}

/// Anggota aktif organisasi yang disebut di alamat, yaitu `{organisasi}`.
///
/// Bukan anggota dan organisasi yang tidak ada mendapat jawaban yang sama,
/// supaya keberadaan pelanggan lain tidak bocor.
#[derive(Clone)]
pub struct Anggota {
    pub id: Uuid,
    pub organisasi: Uuid,
    pub peran: Peran,
    /// Boleh melihat harga sewa dan nominal tagihan.
    pub lihat_nominal: bool,
    /// Semua transaksinya ditolak PostgreSQL bila mencoba mengubah data.
    pub hanya_baca: bool,
    pub langganan: Langganan,
    /// Langganannya berakhir. Rute yang mengubah data sudah ditolak sebelum sampai
    /// ke penangannya, kecuali yang ada di [`TETAP_BOLEH`].
    pub terkunci: bool,
    pub pengguna: Pengguna,
}

/// Perubahan yang tetap boleh di kos hanya-baca: berlangganan lagi, mengurangi
/// pemakaian supaya muat di paket yang lebih kecil, dan mencabut akses orang.
/// Rute baru dengan sendirinya terkunci.
const TETAP_BOLEH: &[(Method, &str)] = &[
    (Method::POST, "/langganan"),
    (Method::POST, "/langganan/{faktur}/bayar"),
    (Method::DELETE, "/langganan/{faktur}"),
    (Method::POST, "/bantuan"),
    (Method::DELETE, "/bantuan"),
    // Hanya mengarsipkan. Memulihkan kamar ditolak penangannya.
    (Method::PUT, "/kamar/{kamar}/arsip"),
    (Method::DELETE, "/anggota/{anggota}"),
    (Method::POST, "/anggota/{anggota}/tautan-sandi"),
    (Method::DELETE, "/undangan/{undangan}"),
    // Menghapus data pribadi adalah hak pemiliknya, jadi tidak bergantung langganan.
    (Method::DELETE, "/penghuni/{penghuni}"),
    (Method::POST, "/penutupan"),
    (Method::DELETE, "/penutupan"),
    (Method::POST, "/notifikasi/dibaca"),
    (Method::POST, "/pemakaian"),
    // Uang yang sudah dibayar penghuni harus tetap tercatat.
    (Method::POST, "/transaksi-online/{transaksi}/periksa"),
    (Method::DELETE, "/pembayaran-online"),
];

/// Jawaban untuk sesi tanpa verifikasi dua langkah di tempat yang khusus admin.
/// Bukan admin tidak diberi tahu bahwa tempatnya ada.
pub async fn tolak_admin(app: &Aplikasi, pengguna: Uuid) -> Result<Galat, Galat> {
    Ok(if langganan::admin(&app.pool, pengguna).await? {
        Galat::PerluDuaLangkah
    } else {
        Galat::TidakDitemukan
    })
}

/// Rute baca yang membawa data keluar. Admin platform tidak pernah boleh memakainya.
const UNDUHAN: &[&str] = &["/ekspor", "/laporan/{jenis}"];

impl FromRequestParts<Aplikasi> for Anggota {
    type Rejection = Galat;

    async fn from_request_parts(bagian: &mut Parts, app: &Aplikasi) -> Result<Self, Galat> {
        let Masuk {
            pengguna,
            dua_langkah,
            ..
        } = Masuk::from_request_parts(bagian, app).await?;
        let organisasi: Uuid = RawPathParams::from_request_parts(bagian, app)
            .await
            .map_err(|_| Galat::TidakDitemukan)?
            .iter()
            .find(|(nama, _)| *nama == "organisasi")
            .and_then(|(_, isi)| isi.parse().ok())
            .ok_or(Galat::TidakDitemukan)?;
        // Bentuk alamat di dalam kos, misalnya `/kamar/{kamar}`.
        let rute = bagian
            .extensions
            .get::<MatchedPath>()
            .and_then(|r| r.as_str().split_once("{organisasi}"))
            .map_or("", |(_, rute)| rute);
        let melihat = matches!(bagian.method, Method::GET | Method::HEAD);
        let Some(k) = akun::keanggotaan(&app.pool, pengguna.id, organisasi).await? else {
            if !dua_langkah {
                return Err(tolak_admin(app, pengguna.id).await?);
            }
            let boleh = melihat && !UNDUHAN.contains(&rute);
            let rute = format!("{} {rute}", bagian.method);
            return Self::bantuan(app, organisasi, pengguna, &rute, bagian.uri.path(), boleh).await;
        };
        let langganan = Langganan::from(k.langganan);
        let terkunci = langganan.keadaan(hari_ini()) == Keadaan::Berakhir;
        let tetap_boleh = || {
            TETAP_BOLEH
                .iter()
                .any(|(m, r)| *m == bagian.method && *r == rute)
        };
        if terkunci && !melihat && !tetap_boleh() {
            return Err(Galat::LanggananBerakhir);
        }
        Ok(Self {
            id: k.id,
            organisasi,
            peran: k.peran.0,
            lihat_nominal: k.peran.0 == Peran::Owner || k.lihat_nominal,
            hanya_baca: false,
            langganan,
            terkunci,
            pengguna,
        })
    }
}

impl Anggota {
    /// Admin platform yang sedang diizinkan owner. Percobaan yang ditolak pun
    /// tercatat. Selain itu, kosnya seperti tidak ada.
    async fn bantuan(
        app: &Aplikasi,
        organisasi: Uuid,
        pengguna: Pengguna,
        rute: &str,
        jalur: &str,
        boleh: bool,
    ) -> Result<Self, Galat> {
        let l = langganan::pakai_izin(&app.pool, organisasi, pengguna.id, rute, jalur)
            .await?
            .ok_or(Galat::TidakDitemukan)?;
        if !boleh {
            return Err(Galat::HanyaMelihat);
        }
        Ok(Self {
            // Bukan anggota, jadi tidak ada data yang ditugaskan atau miliknya.
            id: Uuid::nil(),
            organisasi,
            peran: Peran::Owner,
            lihat_nominal: true,
            hanya_baca: true,
            langganan: l.into(),
            terkunci: false,
            pengguna,
        })
    }

    /// Paketnya harus mencakup laporan setingkat ini.
    pub fn wajib_laporan(&self, tingkat: Laporan) -> Result<(), Galat> {
        if self.langganan.paket.laporan() >= tingkat {
            return Ok(());
        }
        Err(Galat::BatasPaket(match tingkat {
            Laporan::Lengkap => {
                "Unduhan laporan ada di paket Pro. Semua data tetap bisa diunduh di halaman Langganan."
            }
            _ => "Laporan ada di paket Dasar dan Pro.",
        }))
    }
}

impl Anggota {
    pub fn wajib(&self, boleh: &[Peran]) -> Result<(), Galat> {
        if boleh.contains(&self.peran) {
            Ok(())
        } else {
            Err(Galat::TidakDiizinkan)
        }
    }

    pub async fn ruang(&self, app: &Aplikasi) -> Result<Ruang, Galat> {
        let mut ruang = Ruang::mulai(&app.pool, self.organisasi, self.pengguna.id).await?;
        if self.hanya_baca {
            ruang.kunci_baca().await?;
        }
        Ok(ruang)
    }

    /// Owner melihat semuanya. Peran lain hanya yang ditugaskan kepadanya.
    pub fn batas_properti(&self) -> Option<Uuid> {
        (self.peran != Peran::Owner).then_some(self.id)
    }

    /// Bagian data penghuni dan kontrak yang boleh dilihat.
    pub fn lingkup(&self) -> Lingkup {
        match self.peran {
            Peran::Owner => Lingkup::Semua,
            Peran::Penjaga => Lingkup::Tugas(self.id),
            Peran::Penghuni => Lingkup::Sendiri(self.id),
        }
    }

    /// Owner mengurus semua undangan. Peran lain hanya buatannya sendiri.
    pub fn batas_undangan(&self) -> Option<Uuid> {
        (self.peran != Peran::Owner).then_some(self.pengguna.id)
    }
}

/// Isi JSON. Kiriman yang rusak dijawab dengan bentuk kesalahan yang tetap.
pub struct Isi<T>(pub T);

impl<T: DeserializeOwned> FromRequest<Aplikasi> for Isi<T> {
    type Rejection = Galat;

    async fn from_request(req: Request, app: &Aplikasi) -> Result<Self, Galat> {
        Json::from_request(req, app)
            .await
            .map(|Json(isi)| Self(isi))
            .map_err(|_| Galat::PermintaanRusak)
    }
}

/// Bagian alamat. ID yang bentuknya salah sama dengan data yang tidak ada.
pub struct Jalur<T>(pub T);

impl<T: DeserializeOwned + Send> FromRequestParts<Aplikasi> for Jalur<T> {
    type Rejection = Galat;

    async fn from_request_parts(bagian: &mut Parts, app: &Aplikasi) -> Result<Self, Galat> {
        Path::from_request_parts(bagian, app)
            .await
            .map(|Path(isi)| Self(isi))
            .map_err(|_| Galat::TidakDitemukan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn cookie_sesi_ditemukan_di_antara_cookie_lain() {
        let baca = |isi: &'static str| {
            let mut h = HeaderMap::new();
            h.insert(COOKIE, HeaderValue::from_static(isi));
            token_dari(&h).map(str::to_owned)
        };
        assert_eq!(baca("a=1; __Host-sesi=abc; b=2"), Some("abc".into()));
        assert_eq!(baca("sesi=abc; __Host-sesi="), None);
    }

    #[test]
    fn perangkat_dikenali_dari_browser_umum() {
        let baca = |ua: &'static str| {
            let mut h = HeaderMap::new();
            h.insert(USER_AGENT, HeaderValue::from_static(ua));
            perangkat(&h)
        };
        assert_eq!(
            baca("Mozilla/5.0 (Linux; Android 16) AppleWebKit Chrome/140 Mobile Safari/537"),
            "Chrome di Android"
        );
        assert_eq!(
            baca("Mozilla/5.0 (iPhone; CPU iPhone OS 26 like Mac OS X) Version/26 Safari/604"),
            "Safari di iPhone"
        );
        assert_eq!(baca("curl/8"), "Perangkat tidak dikenal");
    }
}
