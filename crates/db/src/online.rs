//! Akun Midtrans milik owner, pembayaran online, dan pengembalian uang.
//!
//! Fungsi yang menerima [`PgPool`] melihat semua pelanggan dan hanya dipakai
//! untuk mencocokkan. Perubahannya sendiri tetap lewat [`Ruang`].

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{kos::tidak_dikenal, ruang::Ruang};

/// Lamanya pembayaran yang lunas ikut dicocokkan setiap hari. Uang QRIS masih
/// bisa dikembalikan dari dasbor Midtrans selama itu.
const HARI_COCOK: i32 = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOnline {
    Menunggu,
    Lunas,
    Kedaluwarsa,
    Batal,
    Gagal,
}

impl StatusOnline {
    pub fn teks(self) -> &'static str {
        match self {
            Self::Menunggu => "menunggu",
            Self::Lunas => "lunas",
            Self::Kedaluwarsa => "kedaluwarsa",
            Self::Batal => "batal",
            Self::Gagal => "gagal",
        }
    }
}

impl TryFrom<String> for StatusOnline {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [
            Self::Menunggu,
            Self::Lunas,
            Self::Kedaluwarsa,
            Self::Batal,
            Self::Gagal,
        ]
        .into_iter()
        .find(|s| s.teks() == teks)
        .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selisih {
    /// Uang yang masuk tidak sama dengan yang diminta.
    JumlahBeda,
    /// Lunas di catatan kita, tetapi tidak di Midtrans.
    TidakAda,
    /// Pengembaliannya tidak sama.
    KembaliBeda,
}

impl Selisih {
    pub fn teks(self) -> &'static str {
        match self {
            Self::JumlahBeda => "jumlah_beda",
            Self::TidakAda => "tidak_ada",
            Self::KembaliBeda => "kembali_beda",
        }
    }
}

impl TryFrom<String> for Selisih {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [Self::JumlahBeda, Self::TidakAda, Self::KembaliBeda]
            .into_iter()
            .find(|s| s.teks() == teks)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, FromRow)]
pub struct AkunMidtrans {
    pub id: Uuid,
    pub uji: bool,
    pub kunci: Option<Vec<u8>>,
    pub akhiran: String,
    pub pembuat: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    pub ditolak: bool,
}

#[derive(Debug, FromRow)]
pub struct Transaksi {
    pub id: Uuid,
    pub akun_id: Uuid,
    pub kontrak_id: Option<Uuid>,
    pub jumlah: i64,
    #[sqlx(try_from = "String")]
    pub status: StatusOnline,
    pub alamat: Option<String>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub kedaluwarsa: Timestamp,
    pub cara: Option<String>,
    pub bisa_kembali: bool,
    pub dibuat_oleh: Uuid,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    /// Detik sejak terakhir ditanyakan ke Midtrans.
    pub diperiksa_detik: Option<i64>,
    pub pembayaran_id: Option<Uuid>,
}

const TRANSAKSI: &str = "SELECT id, akun_id, kontrak_id, jumlah, status, alamat, kedaluwarsa, cara, bisa_kembali,
        dibuat_oleh, dibuat_pada, extract(epoch FROM now() - diperiksa_pada)::bigint AS diperiksa_detik,
        pembayaran_id
    FROM transaksi_online";

/// Selisih yang belum dibereskan owner.
#[derive(Debug, FromRow)]
pub struct Beda {
    pub id: Uuid,
    pub kontrak_id: Uuid,
    pub nama: String,
    pub nomor: String,
    pub nama_properti: String,
    pub jumlah: i64,
    #[sqlx(try_from = "String")]
    pub selisih: Selisih,
    pub jumlah_midtrans: Option<i64>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKembali {
    Diproses,
    Selesai,
    Gagal,
}

impl StatusKembali {
    pub fn teks(self) -> &'static str {
        match self {
            Self::Diproses => "diproses",
            Self::Selesai => "selesai",
            Self::Gagal => "gagal",
        }
    }
}

impl TryFrom<String> for StatusKembali {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [Self::Diproses, Self::Selesai, Self::Gagal]
            .into_iter()
            .find(|s| s.teks() == teks)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct Pengembalian {
    pub id: Uuid,
    pub pembayaran_id: Uuid,
    pub kunci: String,
    pub jumlah: i64,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub tanggal: Date,
    /// Dikirim Midtrans, bukan ditransfer owner sendiri.
    pub midtrans: bool,
    #[sqlx(try_from = "String")]
    pub status: StatusKembali,
    pub alasan: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
}

pub struct IsiKembali<'a> {
    pub kunci: &'a str,
    pub jumlah: i64,
    pub tanggal: Date,
    pub midtrans: bool,
    pub status: StatusKembali,
    pub alasan: &'a str,
    /// Kosong bila ditemukan dari catatan Midtrans.
    pub oleh: Option<Uuid>,
}

impl Ruang {
    // ── Akun ────────────────────────────────────────────────────────────────

    pub async fn akun_midtrans(&mut self) -> Result<Option<AkunMidtrans>, sqlx::Error> {
        sqlx::query_as(
            "SELECT a.id, a.uji, a.kunci, a.akhiran, p.nama AS pembuat, a.dibuat_pada,
                    a.ditolak_pada IS NOT NULL AS ditolak
             FROM akun_midtrans a JOIN pengguna p ON p.id = a.dibuat_oleh
             WHERE a.dilepas_pada IS NULL",
        )
        .fetch_optional(self.koneksi())
        .await
    }

    /// Ganti akun yang aktif. `kunci` sudah terenkripsi dan terikat pada `id`.
    pub async fn sambungkan_midtrans(
        &mut self,
        id: Uuid,
        uji: bool,
        kunci: &[u8],
        akhiran: &str,
    ) -> Result<(), sqlx::Error> {
        self.lepas_midtrans().await?;
        sqlx::query(
            "INSERT INTO akun_midtrans (id, organisasi_id, uji, kunci, akhiran, dibuat_oleh)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(self.organisasi)
        .bind(uji)
        .bind(kunci)
        .bind(akhiran)
        .bind(self.pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Salah bila memang tidak ada yang tersambung.
    pub async fn lepas_midtrans(&mut self) -> Result<bool, sqlx::Error> {
        let hasil =
            sqlx::query("UPDATE akun_midtrans SET dilepas_pada = now() WHERE dilepas_pada IS NULL")
                .execute(self.koneksi())
                .await?;
        Ok(hasil.rows_affected() == 1)
    }

    // ── Transaksi ───────────────────────────────────────────────────────────

    pub async fn buat_transaksi(
        &mut self,
        id: Uuid,
        akun: Uuid,
        kontrak: Option<Uuid>,
        jumlah: i64,
        kedaluwarsa: Timestamp,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO transaksi_online (id, organisasi_id, akun_id, kontrak_id, jumlah, kedaluwarsa, dibuat_oleh)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(self.organisasi)
        .bind(akun)
        .bind(kontrak)
        .bind(jumlah)
        .bind(kedaluwarsa.to_sqlx())
        .bind(self.pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn isi_alamat(&mut self, id: Uuid, alamat: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE transaksi_online SET alamat = $2 WHERE id = $1")
            .bind(id)
            .bind(alamat)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn satu_transaksi(&mut self, id: Uuid) -> Result<Option<Transaksi>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{TRANSAKSI} WHERE id = $1")))
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Terkunci sampai transaksi database selesai. Propertinya dikunci lebih dulu.
    pub async fn kunci_transaksi(&mut self, id: Uuid) -> Result<Option<Transaksi>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{TRANSAKSI} WHERE id = $1 FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(self.koneksi())
        .await
    }

    /// Halaman bayar yang masih bisa dibuka, dari yang terbaru.
    pub async fn transaksi_menunggu(
        &mut self,
        kontrak: Uuid,
    ) -> Result<Vec<Transaksi>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{TRANSAKSI} WHERE kontrak_id = $1 AND status = 'menunggu' AND alamat IS NOT NULL
               AND kedaluwarsa > now() ORDER BY id DESC"
        )))
        .bind(kontrak)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn transaksi_sehari(&mut self, kontrak: Option<Uuid>) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM transaksi_online
             WHERE kontrak_id IS NOT DISTINCT FROM $1 AND dibuat_pada > now() - interval '1 day'",
        )
        .bind(kontrak)
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn percobaan_terakhir(
        &mut self,
        akun: Uuid,
    ) -> Result<Option<Transaksi>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{TRANSAKSI} WHERE akun_id = $1 AND kontrak_id IS NULL ORDER BY id DESC LIMIT 1"
        )))
        .bind(akun)
        .fetch_optional(self.koneksi())
        .await
    }

    pub async fn atur_transaksi(
        &mut self,
        id: Uuid,
        status: StatusOnline,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE transaksi_online SET status = $2, diperiksa_pada = now() WHERE id = $1",
        )
        .bind(id)
        .bind(status.teks())
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// `pembayaran` hanya kosong untuk percobaan.
    pub async fn lunasi_transaksi(
        &mut self,
        id: Uuid,
        pembayaran: Option<Uuid>,
        waktu: Timestamp,
        cara: &str,
        bisa_kembali: bool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE transaksi_online SET status = 'lunas', pembayaran_id = $2, lunas_pada = $3, cara = $4,
                    bisa_kembali = $5, diperiksa_pada = now() WHERE id = $1",
        )
        .bind(id)
        .bind(pembayaran)
        .bind(waktu.to_sqlx())
        .bind(cara)
        .bind(bisa_kembali)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Kosong berarti catatannya cocok lagi. Yang sudah dibereskan owner tidak
    /// ditandai ulang. Benar bila tandanya baru.
    pub async fn tandai_selisih(
        &mut self,
        id: Uuid,
        selisih: Option<Selisih>,
        jumlah: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE transaksi_online SET selisih = $2, jumlah_midtrans = $3
             WHERE id = $1 AND selisih IS DISTINCT FROM $2 AND selisih_selesai_pada IS NULL",
        )
        .bind(id)
        .bind(selisih.map(Selisih::teks))
        .bind(jumlah)
        .execute(self.koneksi())
        .await?;
        Ok(selisih.is_some() && hasil.rows_affected() == 1)
    }

    pub async fn daftar_selisih(&mut self) -> Result<Vec<Beda>, sqlx::Error> {
        sqlx::query_as(
            "SELECT o.id, o.kontrak_id, p.nama, m.nomor, r.nama AS nama_properti, o.jumlah, o.selisih,
                    o.jumlah_midtrans, o.dibuat_pada
             FROM transaksi_online o JOIN kontrak k ON k.id = o.kontrak_id
             JOIN penghuni p ON p.id = k.penghuni_id JOIN kamar m ON m.id = k.kamar_id
             JOIN properti r ON r.id = m.properti_id
             WHERE o.selisih IS NOT NULL AND o.selisih_selesai_pada IS NULL ORDER BY o.id DESC",
        )
        .fetch_all(self.koneksi())
        .await
    }

    /// Salah bila tidak ada selisih yang terbuka.
    pub async fn bereskan_selisih(&mut self, id: Uuid) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE transaksi_online SET selisih_selesai_pada = now()
             WHERE id = $1 AND selisih IS NOT NULL AND selisih_selesai_pada IS NULL",
        )
        .bind(id)
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected() == 1)
    }

    // ── Pengembalian ────────────────────────────────────────────────────────

    /// Pengembalian semua pembayaran itu, dari yang paling lama.
    pub async fn pengembalian(
        &mut self,
        pembayaran: &[Uuid],
    ) -> Result<Vec<Pengembalian>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, pembayaran_id, kunci, jumlah, tanggal, lewat = 'midtrans' AS midtrans, status, alasan,
                    dibuat_pada
             FROM pengembalian WHERE pembayaran_id = ANY($1) ORDER BY id",
        )
        .bind(pembayaran)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn catat_pengembalian(
        &mut self,
        pembayaran: Uuid,
        isi: &IsiKembali<'_>,
    ) -> Result<Uuid, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO pengembalian (organisasi_id, pembayaran_id, kunci, jumlah, tanggal, lewat, status,
                                       alasan, dibuat_oleh)
             VALUES ($1, $2, $3, $4, $5, CASE WHEN $6 THEN 'midtrans' ELSE 'manual' END, $7, $8, $9)
             RETURNING id",
        )
        .bind(self.organisasi)
        .bind(pembayaran)
        .bind(isi.kunci)
        .bind(isi.jumlah)
        .bind(isi.tanggal.to_sqlx())
        .bind(isi.midtrans)
        .bind(isi.status.teks())
        .bind(isi.alasan)
        .bind(isi.oleh)
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn atur_pengembalian(
        &mut self,
        id: Uuid,
        status: StatusKembali,
        tanggal: Date,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE pengembalian SET status = $2, tanggal = $3 WHERE id = $1")
            .bind(id)
            .bind(status.teks())
            .bind(tanggal.to_sqlx())
            .execute(self.koneksi())
            .await?;
        Ok(())
    }
}

// ── Mencocokkan, untuk semua pelanggan ──────────────────────────────────────

/// Kunci yang bisa dipakai menanyakan sebuah transaksi.
#[derive(Debug, FromRow)]
pub struct KunciAkun {
    pub akun_id: Uuid,
    pub uji: bool,
    pub kunci: Vec<u8>,
    /// Akun yang membuat transaksinya. Yang lain adalah penggantinya, untuk
    /// server key yang diganti di dasbor Midtrans.
    pub asli: bool,
}

/// Organisasi dan properti sebuah transaksi. Percobaan tidak punya properti.
pub async fn letak_transaksi(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<(Uuid, Option<Uuid>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.organisasi_id, m.properti_id FROM transaksi_online o
         LEFT JOIN kontrak k ON k.id = o.kontrak_id LEFT JOIN kamar m ON m.id = k.kamar_id
         WHERE o.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

/// Yang asli selalu lebih dulu.
pub async fn kunci_akun(pool: &PgPool, transaksi: Uuid) -> Result<Vec<KunciAkun>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id AS akun_id, a.uji, a.kunci, a.id = o.akun_id AS asli
         FROM transaksi_online o JOIN akun_midtrans s ON s.id = o.akun_id
         JOIN akun_midtrans a ON a.organisasi_id = o.organisasi_id AND a.uji = s.uji
              AND (a.id = s.id OR a.dilepas_pada IS NULL)
         WHERE o.id = $1 AND a.kunci IS NOT NULL ORDER BY asli DESC",
    )
    .bind(transaksi)
    .fetch_all(pool)
    .await
}

/// Midtrans menolak kunci akun ini. Hasilnya organisasinya, bila akunnya masih
/// dipakai dan baru sekarang ditolak.
pub async fn tolak_akun(pool: &PgPool, akun: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE akun_midtrans SET ditolak_pada = now()
         WHERE id = $1 AND ditolak_pada IS NULL AND dilepas_pada IS NULL RETURNING organisasi_id",
    )
    .bind(akun)
    .fetch_optional(pool)
    .await
}

/// Yang masih menunggu, dari yang paling lama tidak diperiksa.
pub async fn transaksi_tertunda(pool: &PgPool, batas: i64) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT o.id FROM transaksi_online o
         WHERE o.status = 'menunggu' AND o.dibuat_pada < now() - interval '10 minutes'
         ORDER BY o.diperiksa_pada NULLS FIRST, o.id LIMIT $1",
    )
    .bind(batas)
    .fetch_all(pool)
    .await
}

const DICOCOKKAN: &str = "(o.status = 'menunggu'
        OR (o.status = 'lunas' AND o.kontrak_id IS NOT NULL
            AND o.lunas_pada > now() - make_interval(days => $1)))
    AND EXISTS (SELECT FROM akun_midtrans a WHERE a.id = o.akun_id AND a.kunci IS NOT NULL)";

/// Organisasi yang punya transaksi untuk dicocokkan hari ini.
pub async fn organisasi_dicocokkan(pool: &PgPool) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT o.organisasi_id FROM transaksi_online o WHERE {DICOCOKKAN} ORDER BY 1"
    )))
    .bind(HARI_COCOK)
    .fetch_all(pool)
    .await
}

pub async fn transaksi_dicocokkan(
    pool: &PgPool,
    organisasi: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT o.id FROM transaksi_online o WHERE {DICOCOKKAN} AND o.organisasi_id = $2
         ORDER BY o.diperiksa_pada NULLS FIRST, o.id"
    )))
    .bind(HARI_COCOK)
    .bind(organisasi)
    .fetch_all(pool)
    .await
}

/// Buang kunci akun yang sudah dilepas dan tidak punya urusan yang tertunda.
pub async fn buang_kunci_lama(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let hasil = sqlx::query(
        "UPDATE akun_midtrans a SET kunci = NULL
         WHERE a.kunci IS NOT NULL AND a.dilepas_pada IS NOT NULL
           AND NOT EXISTS (
               SELECT FROM transaksi_online o LEFT JOIN pengembalian g
                    ON g.pembayaran_id = o.pembayaran_id AND g.status = 'diproses'
               WHERE o.akun_id = a.id AND (o.status = 'menunggu' OR g.id IS NOT NULL))",
    )
    .execute(pool)
    .await?;
    Ok(hasil.rows_affected())
}
