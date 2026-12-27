//! Kotak masuk, pengumuman, pengingat tagihan, dan langganan push.

use jiff::Timestamp;
use kos_domain::{
    notifikasi::{pengingat, sebutan_tempo, waktunya},
    tagihan::hitung,
};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    kontrak::Lingkup, kos::tidak_dikenal, langganan::belum_terkunci, ruang::Ruang, tagihan::Tagihan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jenis {
    Tagihan,
    Pembayaran,
    Keluhan,
    Pengumuman,
    Langganan,
    /// Permintaan penghapusan data dan penutupan kos.
    DataPribadi,
}

impl Jenis {
    pub fn teks(self) -> &'static str {
        match self {
            Self::Tagihan => "tagihan",
            Self::Pembayaran => "pembayaran",
            Self::Keluhan => "keluhan",
            Self::Pengumuman => "pengumuman",
            Self::Langganan => "langganan",
            Self::DataPribadi => "data_pribadi",
        }
    }
}

impl TryFrom<String> for Jenis {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [
            Self::Tagihan,
            Self::Pembayaran,
            Self::Keluhan,
            Self::Pengumuman,
            Self::Langganan,
            Self::DataPribadi,
        ]
        .into_iter()
        .find(|j| j.teks() == teks)
        .ok_or_else(|| tidak_dikenal(&teks))
    }
}

/// Siapa yang dikabari. Pelakunya sendiri tidak pernah ikut.
#[derive(Debug, Clone, Copy)]
pub enum Penerima {
    Owner,
    /// Owner dan penjaga yang bertugas di properti ini.
    Pengelola(Uuid),
    /// Satu akun.
    Orang(Uuid),
    /// Penghuni pemilik kontrak ini.
    Kontrak(Uuid),
    /// Semua penghuni yang tinggal atau akan masuk di properti ini.
    PenghuniProperti(Uuid),
}

impl Penerima {
    fn saringan(self) -> (&'static str, Option<Uuid>) {
        match self {
            Self::Owner => ("a.peran = 'owner' AND $2::uuid IS NULL", None),
            Self::Pengelola(id) => (
                "(a.peran = 'owner' OR (a.peran = 'penjaga' AND EXISTS (
                     SELECT FROM penugasan t WHERE t.keanggotaan_id = a.id AND t.properti_id = $2)))",
                Some(id),
            ),
            Self::Orang(id) => ("a.pengguna_id = $2", Some(id)),
            Self::Kontrak(id) => (
                "EXISTS (SELECT FROM kontrak k JOIN penghuni p ON p.id = k.penghuni_id
                         WHERE k.id = $2 AND p.keanggotaan_id = a.id)",
                Some(id),
            ),
            Self::PenghuniProperti(id) => (
                "EXISTS (SELECT FROM kontrak k JOIN penghuni p ON p.id = k.penghuni_id
                         JOIN kamar m ON m.id = k.kamar_id
                         WHERE m.properti_id = $2 AND k.status = 'aktif' AND p.keanggotaan_id = a.id)",
                Some(id),
            ),
        }
    }
}

/// Nominal tidak pernah disebut, karena isinya tampil di layar yang terkunci.
#[derive(Debug, Clone)]
pub struct Kabar {
    pub jenis: Jenis,
    pub judul: String,
    pub isi: String,
    /// Halaman di dalam kos ini, misalnya `/tagihan`.
    pub tujuan: String,
    /// Kabar dengan kunci yang sama hanya masuk sekali. Kosong berarti selalu baru.
    pub kunci: Option<String>,
    pub pengumuman: Option<Uuid>,
}

#[derive(Debug, FromRow)]
pub struct Notifikasi {
    pub id: Uuid,
    #[sqlx(try_from = "String")]
    pub jenis: Jenis,
    pub judul: String,
    pub isi: String,
    pub tujuan: String,
    pub dibaca: bool,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
}

#[derive(Debug, FromRow)]
pub struct Pengumuman {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nama_properti: String,
    pub judul: String,
    pub isi: String,
    pub pembuat_id: Uuid,
    pub pembuat: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    pub penerima: i64,
    pub dibaca: i64,
}

impl Ruang {
    /// Taruh kabar di kotak masuk penerimanya. Pengirimannya menyusul setelah
    /// transaksi ini tersimpan.
    pub async fn kabari(&mut self, untuk: Penerima, k: &Kabar) -> Result<u64, sqlx::Error> {
        let (saringan, id) = untuk.saringan();
        let kunci = k
            .kunci
            .clone()
            .unwrap_or_else(|| Uuid::now_v7().to_string());
        let hasil = sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO notifikasi (organisasi_id, pengguna_id, jenis, kunci, judul, isi, tujuan, pengumuman_id)
             SELECT $1, a.pengguna_id, $4::text::jenis_notifikasi, $5, $6, $7, $8, $9
             FROM keanggotaan a
             WHERE a.dicabut_pada IS NULL AND a.pengguna_id <> $3 AND {saringan}
             ON CONFLICT DO NOTHING"
        )))
        .bind(self.organisasi)
        .bind(id)
        .bind(self.pelaku)
        .bind(k.jenis.teks())
        .bind(kunci)
        .bind(&k.judul)
        .bind(&k.isi)
        .bind(&k.tujuan)
        .bind(k.pengumuman)
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected())
    }

    /// Kabar untuk pelaku sendiri, yang terbaru lebih dulu.
    pub async fn kotak_masuk(&mut self) -> Result<Vec<Notifikasi>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, jenis::text AS jenis, judul, isi, tujuan, dibaca_pada IS NOT NULL AS dibaca, dibuat_pada
             FROM notifikasi WHERE pengguna_id = $1 ORDER BY id DESC LIMIT 100",
        )
        .bind(self.pelaku)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn belum_dibaca(&mut self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM notifikasi WHERE pengguna_id = $1 AND dibaca_pada IS NULL",
        )
        .bind(self.pelaku)
        .fetch_one(self.koneksi())
        .await
    }

    /// Kabar milik pelaku yang menuju satu halaman, atau semuanya.
    pub async fn tandai_dibaca(&mut self, tujuan: Option<&str>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE notifikasi SET dibaca_pada = now()
             WHERE pengguna_id = $1 AND dibaca_pada IS NULL AND ($2::text IS NULL OR tujuan = $2)",
        )
        .bind(self.pelaku)
        .bind(tujuan)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn atur_pengingat(
        &mut self,
        properti: Uuid,
        hari: &[i16],
        jam: i16,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE properti SET ingatkan_hari = $2, ingatkan_jam = $3 WHERE id = $1")
            .bind(properti)
            .bind(hari)
            .bind(jam)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    // ── Pengumuman ──────────────────────────────────────────────────────────

    /// Yang belum ditarik. Penghuni hanya melihat kos tempat ia tinggal.
    pub async fn daftar_pengumuman(
        &mut self,
        lingkup: Lingkup,
    ) -> Result<Vec<Pengumuman>, sqlx::Error> {
        sqlx::query_as(
            "SELECT u.id, u.properti_id, r.nama AS nama_properti, u.judul, u.isi,
                    u.dibuat_oleh AS pembuat_id, g.nama AS pembuat, u.dibuat_pada,
                    count(n.id) AS penerima, count(n.dibaca_pada) AS dibaca
             FROM pengumuman u
             JOIN properti r ON r.id = u.properti_id
             JOIN pengguna g ON g.id = u.dibuat_oleh
             LEFT JOIN notifikasi n ON n.pengumuman_id = u.id
             WHERE u.ditarik_pada IS NULL
               AND ($1::uuid IS NULL OR EXISTS (
                   SELECT FROM penugasan t WHERE t.properti_id = u.properti_id AND t.keanggotaan_id = $1))
               AND ($2::uuid IS NULL OR EXISTS (
                   SELECT FROM kontrak k JOIN penghuni p ON p.id = k.penghuni_id JOIN kamar m ON m.id = k.kamar_id
                   WHERE m.properti_id = u.properti_id AND k.status = 'aktif' AND p.keanggotaan_id = $2))
             GROUP BY u.id, r.nama, g.nama ORDER BY u.id DESC LIMIT 50",
        )
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .fetch_all(self.koneksi())
        .await
    }

    /// Pengumuman dengan kunci ini, beserta pembuat dan propertinya.
    pub async fn pengumuman_berkunci(
        &mut self,
        kunci: Uuid,
    ) -> Result<Option<(Uuid, Uuid, Uuid)>, sqlx::Error> {
        sqlx::query_as("SELECT id, dibuat_oleh, properti_id FROM pengumuman WHERE kunci = $1")
            .bind(kunci)
            .fetch_optional(self.koneksi())
            .await
    }

    pub async fn buat_pengumuman(
        &mut self,
        properti: Uuid,
        kunci: Uuid,
        judul: &str,
        isi: &str,
    ) -> Result<Uuid, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO pengumuman (organisasi_id, properti_id, kunci, judul, isi, dibuat_oleh)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(properti)
        .bind(kunci)
        .bind(judul)
        .bind(isi)
        .bind(self.pelaku)
        .fetch_one(self.koneksi())
        .await
    }

    /// Hilang dari daftar dan dari kotak masuk semua penerimanya.
    pub async fn tarik_pengumuman(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE pengumuman SET ditarik_pada = now() WHERE id = $1")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        sqlx::query("DELETE FROM notifikasi WHERE pengumuman_id = $1")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }
}

// ── Pengingat tagihan, untuk semua pelanggan ────────────────────────────────

/// Properti yang memakai pengingat dan punya penghuni berakun, beserta organisasinya.
pub async fn properti_diingatkan(pool: &PgPool) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT r.organisasi_id, r.id FROM properti r
         JOIN kamar m ON m.properti_id = r.id JOIN kontrak k ON k.kamar_id = m.id
         JOIN penghuni p ON p.id = k.penghuni_id
         WHERE k.status = 'aktif' AND p.keanggotaan_id IS NOT NULL AND r.ingatkan_hari <> '{{}}' AND {}
         ORDER BY r.organisasi_id, r.id",
        belum_terkunci("r.organisasi_id")
    )))
    .fetch_all(pool)
    .await
}

/// Taruh pengingat hari ini di kotak masuk penghuni. Aman dipanggil berulang.
pub async fn ingatkan_properti(
    pool: &PgPool,
    organisasi: Uuid,
    properti: Uuid,
    kini: Timestamp,
) -> Result<u64, sqlx::Error> {
    let mut ruang = Ruang::mulai(pool, organisasi, Uuid::nil()).await?;
    let Some(b) = ruang.bangunan(properti, None).await? else {
        return Ok(0);
    };
    let zona = b.zona_waktu.0;
    if !waktunya(b.ingatkan_jam, zona.jam(kini)) {
        return Ok(0);
    }
    let hari_ini = zona.tanggal(kini);
    // Yang buktinya masih diperiksa owner tidak ditagih lagi.
    let kontrak: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT k.id, m.nomor FROM kontrak k
         JOIN kamar m ON m.id = k.kamar_id JOIN penghuni p ON p.id = k.penghuni_id
         WHERE m.properti_id = $1 AND k.status = 'aktif' AND p.keanggotaan_id IS NOT NULL
           AND NOT EXISTS (SELECT FROM pembayaran y WHERE y.kontrak_id = k.id AND y.status = 'menunggu')
         ORDER BY k.id",
    )
    .bind(properti)
    .fetch_all(ruang.koneksi())
    .await?;
    let buku = ruang.semua_buku(Some(properti)).await?;
    let mut masuk = 0;
    for (id, nomor) in kontrak {
        let Some((tagihan, bayar)) = buku.get(&id) else {
            continue;
        };
        let isi: Vec<_> = tagihan.iter().map(Tagihan::hitungan).collect();
        let posisi = hitung(&isi, bayar, hari_ini).posisi;
        for (t, p) in isi.iter().zip(&posisi) {
            let selisih = (hari_ini - t.jatuh_tempo).get_days();
            let Some(hari) = pengingat(&b.ingatkan_hari, selisih).filter(|_| p.sisa(t) > 0) else {
                continue;
            };
            let kabar = Kabar {
                jenis: Jenis::Tagihan,
                judul: format!("Tagihan kamar {nomor} {}", sebutan_tempo(selisih)),
                isi: format!("{}. Buka untuk melihat jumlah dan cara bayarnya.", b.nama),
                tujuan: "/tagihan".to_owned(),
                // Tagihan bisa disusun ulang dengan ID baru, jadi yang dipakai tanggalnya.
                kunci: Some(format!("tagihan:{id}:{}:{hari}", t.jatuh_tempo)),
                pengumuman: None,
            };
            masuk += ruang.kabari(Penerima::Kontrak(id), &kabar).await?;
        }
    }
    ruang.simpan().await?;
    Ok(masuk)
}

// ── Pengiriman salinan. Berjalan sebagai pemilik tabel, di luar organisasi. ─

#[derive(Debug, FromRow)]
pub struct Kiriman {
    pub id: Uuid,
    pub pengguna_id: Uuid,
    pub organisasi_id: Uuid,
    pub organisasi: String,
    pub judul: String,
    pub isi: String,
    pub tujuan: String,
    pub percobaan: i16,
    /// Kosong bila pengguna tidak punya email atau mematikannya.
    pub email: Option<String>,
}

/// Ambil kabar yang belum dikirim. Pengirim lain tidak mendapat kabar yang sama
/// selama lima menit. Kabar yang lebih tua dari 12 jam tidak dikirim lagi.
pub async fn ambil_kiriman(
    pool: &PgPool,
    organisasi: Option<Uuid>,
    batas: i64,
) -> Result<Vec<Kiriman>, sqlx::Error> {
    sqlx::query_as(
        "WITH pilih AS (
             SELECT n.id FROM notifikasi n
             WHERE n.selesai_pada IS NULL AND n.dibaca_pada IS NULL AND n.percobaan < 5
               AND n.dibuat_pada > now() - interval '12 hours'
               AND (n.diambil_pada IS NULL OR n.diambil_pada < now() - interval '5 minutes')
               AND ($1::uuid IS NULL OR n.organisasi_id = $1)
               AND EXISTS (SELECT FROM keanggotaan a WHERE a.organisasi_id = n.organisasi_id
                           AND a.pengguna_id = n.pengguna_id AND a.dicabut_pada IS NULL)
             ORDER BY n.dibuat_pada LIMIT $2 FOR UPDATE SKIP LOCKED
         )
         UPDATE notifikasi n SET diambil_pada = now(), percobaan = n.percobaan + 1
         FROM pilih, pengguna g, organisasi o
         WHERE n.id = pilih.id AND g.id = n.pengguna_id AND o.id = n.organisasi_id
         RETURNING n.id, n.pengguna_id, n.organisasi_id, o.nama AS organisasi, n.judul, n.isi, n.tujuan,
                   n.percobaan, CASE WHEN g.kabar_email THEN g.email END AS email",
    )
    .bind(organisasi)
    .bind(batas)
    .fetch_all(pool)
    .await
}

pub async fn selesai_kirim(pool: &PgPool, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE notifikasi SET selesai_pada = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct Langganan {
    pub alamat: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
}

/// Perangkat pengguna yang masih masuk dan mengizinkan push.
pub async fn langganan(pool: &PgPool, pengguna: Uuid) -> Result<Vec<Langganan>, sqlx::Error> {
    sqlx::query_as(
        "SELECT l.alamat, l.p256dh, l.auth FROM langganan_push l JOIN sesi s ON s.id = l.sesi_id
         WHERE l.pengguna_id = $1 AND s.kedaluwarsa > now() ORDER BY l.dibuat_pada",
    )
    .bind(pengguna)
    .fetch_all(pool)
    .await
}

pub async fn langganan_sesi(pool: &PgPool, sesi: Uuid) -> Result<Option<Langganan>, sqlx::Error> {
    sqlx::query_as("SELECT alamat, p256dh, auth FROM langganan_push WHERE sesi_id = $1")
        .bind(sesi)
        .fetch_optional(pool)
        .await
}

/// Satu browser hanya melayani akun yang terakhir masuk di sana.
pub async fn simpan_langganan(
    pool: &PgPool,
    sesi: Uuid,
    pengguna: Uuid,
    l: &Langganan,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM langganan_push WHERE alamat = $1 AND sesi_id <> $2")
        .bind(&l.alamat)
        .bind(sesi)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO langganan_push (sesi_id, pengguna_id, alamat, p256dh, auth) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (sesi_id) DO UPDATE
         SET alamat = EXCLUDED.alamat, p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth",
    )
    .bind(sesi)
    .bind(pengguna)
    .bind(&l.alamat)
    .bind(&l.p256dh)
    .bind(&l.auth)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub async fn hapus_langganan_sesi(pool: &PgPool, sesi: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM langganan_push WHERE sesi_id = $1")
        .bind(sesi)
        .execute(pool)
        .await?;
    Ok(())
}

/// Untuk langganan yang sudah dicabut di perangkatnya.
pub async fn hapus_langganan(pool: &PgPool, alamat: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM langganan_push WHERE alamat = $1")
        .bind(alamat)
        .execute(pool)
        .await?;
    Ok(())
}

/// PKCS #8 dan bagian publiknya.
pub async fn kunci_push(pool: &PgPool) -> Result<Option<(Vec<u8>, Vec<u8>)>, sqlx::Error> {
    sqlx::query_as("SELECT pkcs8, publik FROM kunci_push")
        .fetch_optional(pool)
        .await
}

/// Yang pertama tersimpan yang dipakai, walaupun dibuat bersamaan.
pub async fn simpan_kunci_push(
    pool: &PgPool,
    pkcs8: &[u8],
    publik: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO kunci_push (pkcs8, publik) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(pkcs8)
        .bind(publik)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn kabar_email(pool: &PgPool, pengguna: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT kabar_email FROM pengguna WHERE id = $1")
        .bind(pengguna)
        .fetch_one(pool)
        .await
}

pub async fn atur_kabar_email(
    pool: &PgPool,
    pengguna: Uuid,
    nyala: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE pengguna SET kabar_email = $2 WHERE id = $1")
        .bind(pengguna)
        .bind(nyala)
        .execute(pool)
        .await?;
    Ok(())
}

/// Dijalankan setiap hari.
/// Kabar untuk semua owner sebuah kos. Tidak ada pelaku, karena datangnya dari
/// Tom Kos.
pub async fn kabari_owner(
    pool: &PgPool,
    organisasi: Uuid,
    kabar: &Kabar,
) -> Result<(), sqlx::Error> {
    let mut ruang = Ruang::mulai(pool, organisasi, Uuid::nil()).await?;
    ruang.kabari(Penerima::Owner, kabar).await?;
    ruang.simpan().await
}

pub async fn bersihkan(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM notifikasi WHERE dibuat_pada < now() - interval '180 days'")
        .execute(pool)
        .await?;
    Ok(())
}
