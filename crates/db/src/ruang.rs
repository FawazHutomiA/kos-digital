//! Satu-satunya jalan ke data milik pelanggan.
//!
//! [`Ruang`] adalah transaksi yang memakai peran `kos_aplikasi`, sehingga
//! PostgreSQL sendiri menyaring baris organisasi lain, termasuk bila sebuah
//! query lupa menyebut organisasinya.

use jiff::Timestamp;
use sqlx::{FromRow, PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::akun::PeranDb;

pub struct Ruang {
    tx: Transaction<'static, Postgres>,
    pub(crate) organisasi: Uuid,
    pub(crate) pelaku: Uuid,
}

#[derive(Debug, FromRow)]
pub struct Properti {
    pub id: Uuid,
    pub nama: String,
    pub jumlah_lantai: i16,
    /// Tanpa kamar yang diarsipkan.
    pub jumlah_kamar: i64,
}

#[derive(Debug, FromRow)]
pub struct Anggota {
    pub id: Uuid,
    pub pengguna_id: Uuid,
    pub nama: String,
    pub email: Option<String>,
    pub nomor_hp: Option<String>,
    #[sqlx(try_from = "String")]
    pub peran: PeranDb,
    pub lihat_nominal: bool,
    pub properti: Vec<Uuid>,
}

#[derive(Debug, FromRow)]
pub struct Undangan {
    pub id: Uuid,
    #[sqlx(try_from = "String")]
    pub peran: PeranDb,
    pub pengundang: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub kedaluwarsa: Timestamp,
    pub properti: Vec<String>,
    pub penghuni: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct Catatan {
    pub id: Uuid,
    pub pelaku: String,
    pub aksi: String,
    pub sasaran: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub waktu: Timestamp,
}

impl Ruang {
    /// Keanggotaan pelaku harus sudah diperiksa sebelum memanggil ini.
    pub async fn mulai(pool: &PgPool, organisasi: Uuid, pelaku: Uuid) -> Result<Self, sqlx::Error> {
        let mut tx = pool.begin().await?;
        // Nilai "true" berarti hanya berlaku sampai transaksi ini selesai, jadi
        // aman walaupun sambungannya dipakai bergantian.
        sqlx::query(
            "SELECT set_config('kos.organisasi', $1, true), set_config('role', 'kos_aplikasi', true)",
        )
        .bind(organisasi.to_string())
        .execute(&mut *tx)
        .await?;
        Ok(Self {
            tx,
            organisasi,
            pelaku,
        })
    }

    /// Tanpa ini semua perubahan dibatalkan.
    pub async fn simpan(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await
    }

    pub fn koneksi(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// Untuk pekerjaan otomatis yang dimulai oleh seseorang.
    pub fn atas_nama(&mut self, pelaku: Uuid) {
        self.pelaku = pelaku;
    }

    pub async fn catat(&mut self, aksi: &str, sasaran: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO log_audit (organisasi_id, pelaku_id, aksi, sasaran) VALUES ($1, $2, $3, $4)",
        )
        .bind(self.organisasi)
        .bind(self.pelaku)
        .bind(aksi)
        .bind(sasaran)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    pub async fn riwayat(&mut self) -> Result<Vec<Catatan>, sqlx::Error> {
        sqlx::query_as(
            "SELECT l.id, p.nama AS pelaku, l.aksi, l.sasaran, l.waktu
             FROM log_audit l JOIN pengguna p ON p.id = l.pelaku_id
             ORDER BY l.id DESC LIMIT 100",
        )
        .fetch_all(&mut *self.tx)
        .await
    }

    pub async fn nama_organisasi(&mut self) -> Result<String, sqlx::Error> {
        sqlx::query_scalar("SELECT nama FROM organisasi WHERE id = $1")
            .bind(self.organisasi)
            .fetch_one(&mut *self.tx)
            .await
    }

    // ── Properti ────────────────────────────────────────────────────────────

    /// Semua properti, atau hanya yang ditugaskan kepada satu anggota.
    pub async fn properti(&mut self, anggota: Option<Uuid>) -> Result<Vec<Properti>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, nama, jumlah_lantai,
                    (SELECT count(*) FROM kamar k WHERE k.properti_id = p.id AND k.diarsipkan_pada IS NULL) AS jumlah_kamar
             FROM properti p
             WHERE $1::uuid IS NULL OR EXISTS (
                 SELECT FROM penugasan t WHERE t.properti_id = p.id AND t.keanggotaan_id = $1
             )
             ORDER BY nama",
        )
        .bind(anggota)
        .fetch_all(&mut *self.tx)
        .await
    }

    // ── Anggota ─────────────────────────────────────────────────────────────

    pub async fn anggota(&mut self) -> Result<Vec<Anggota>, sqlx::Error> {
        sqlx::query_as(
            "SELECT k.id, k.pengguna_id, p.nama, p.email, p.nomor_hp, k.peran::text AS peran, k.lihat_nominal,
                    ARRAY(SELECT t.properti_id FROM penugasan t WHERE t.keanggotaan_id = k.id) AS properti
             FROM keanggotaan k JOIN pengguna p ON p.id = k.pengguna_id
             WHERE k.dicabut_pada IS NULL
             ORDER BY k.peran, p.nama, k.id",
        )
        .fetch_all(&mut *self.tx)
        .await
    }

    /// Kunci satu anggota aktif sampai transaksi selesai.
    pub async fn satu_anggota(
        &mut self,
        id: Uuid,
    ) -> Result<Option<(Uuid, String, PeranDb)>, sqlx::Error> {
        let baris: Option<(Uuid, String, String)> = sqlx::query_as(
            "SELECT k.pengguna_id, p.nama, k.peran::text
             FROM keanggotaan k JOIN pengguna p ON p.id = k.pengguna_id
             WHERE k.id = $1 AND k.dicabut_pada IS NULL FOR UPDATE OF k",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        baris
            .map(|(pengguna, nama, peran)| Ok((pengguna, nama, peran.try_into()?)))
            .transpose()
    }

    /// Kunci semua owner aktif sampai transaksi selesai.
    pub async fn kunci_owner(&mut self) -> Result<Vec<Uuid>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT id FROM keanggotaan WHERE peran = 'owner' AND dicabut_pada IS NULL
             ORDER BY id FOR UPDATE",
        )
        .fetch_all(&mut *self.tx)
        .await
    }

    pub async fn atur_anggota(
        &mut self,
        id: Uuid,
        properti: &[Uuid],
        lihat_nominal: bool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE keanggotaan SET lihat_nominal = $2 WHERE id = $1")
            .bind(id)
            .bind(lihat_nominal)
            .execute(&mut *self.tx)
            .await?;
        self.lepas_penugasan(id).await?;
        sqlx::query(
            "INSERT INTO penugasan (organisasi_id, keanggotaan_id, properti_id)
             SELECT DISTINCT $1::uuid, $2::uuid, p FROM unnest($3::uuid[]) AS p",
        )
        .bind(self.organisasi)
        .bind(id)
        .bind(properti)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn lepas_penugasan(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM penugasan WHERE keanggotaan_id = $1")
            .bind(id)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Cabut akses, akhiri semua sesinya, dan batalkan undangan yang ia buat.
    pub async fn cabut_anggota(&mut self, id: Uuid, pengguna: Uuid) -> Result<(), sqlx::Error> {
        self.lepas_penugasan(id).await?;
        for (perintah, sasaran) in [
            (
                "UPDATE keanggotaan SET dicabut_pada = now(), lihat_nominal = false WHERE id = $1",
                id,
            ),
            (
                "UPDATE undangan SET dibatalkan_pada = now()
                 WHERE dibuat_oleh = $1 AND dipakai_pada IS NULL AND dibatalkan_pada IS NULL",
                pengguna,
            ),
            ("DELETE FROM tautan_sandi WHERE pengguna_id = $1", pengguna),
            ("DELETE FROM sesi WHERE pengguna_id = $1", pengguna),
        ] {
            sqlx::query(perintah)
                .bind(sasaran)
                .execute(&mut *self.tx)
                .await?;
        }
        Ok(())
    }

    /// Salah bila akun itu owner atau dipakai juga di organisasi lain.
    pub async fn buat_tautan_sandi(
        &mut self,
        pengguna: Uuid,
        token_hash: &[u8],
    ) -> Result<bool, sqlx::Error> {
        sqlx::query("DELETE FROM tautan_sandi WHERE pengguna_id = $1")
            .bind(pengguna)
            .execute(&mut *self.tx)
            .await?;
        let hasil = sqlx::query(
            "INSERT INTO tautan_sandi (token_hash, pengguna_id, organisasi_id, kedaluwarsa)
             SELECT $1, $2, $3, now() + interval '1 day' WHERE hanya_di_organisasi($2, $3)",
        )
        .bind(token_hash)
        .bind(pengguna)
        .bind(self.organisasi)
        .execute(&mut *self.tx)
        .await?;
        Ok(hasil.rows_affected() == 1)
    }

    // ── Undangan ────────────────────────────────────────────────────────────

    /// Undangan yang masih bisa dipakai. `pembuat` membatasi ke buatan satu orang.
    pub async fn undangan(&mut self, pembuat: Option<Uuid>) -> Result<Vec<Undangan>, sqlx::Error> {
        sqlx::query_as(
            "SELECT u.id, u.peran::text AS peran, p.nama AS pengundang, u.kedaluwarsa,
                    ARRAY(SELECT r.nama FROM undangan_properti t JOIN properti r ON r.id = t.properti_id
                          WHERE t.undangan_id = u.id ORDER BY r.nama) AS properti,
                    (SELECT h.nama FROM penghuni h WHERE h.id = u.penghuni_id) AS penghuni
             FROM undangan u JOIN pengguna p ON p.id = u.dibuat_oleh
             WHERE u.dipakai_pada IS NULL AND u.dibatalkan_pada IS NULL AND u.kedaluwarsa > now()
               AND ($1::uuid IS NULL OR u.dibuat_oleh = $1)
             ORDER BY u.id DESC",
        )
        .bind(pembuat)
        .fetch_all(&mut *self.tx)
        .await
    }

    pub async fn buat_undangan(
        &mut self,
        peran: PeranDb,
        properti: &[Uuid],
        penghuni: Option<Uuid>,
        token_hash: &[u8],
    ) -> Result<(Uuid, Timestamp), sqlx::Error> {
        let (id, kedaluwarsa): (Uuid, jiff_sqlx::Timestamp) = sqlx::query_as(
            "INSERT INTO undangan (organisasi_id, token_hash, peran, dibuat_oleh, penghuni_id, kedaluwarsa)
             VALUES ($1, $2, $3::text::peran, $4, $5, now() + interval '3 days')
             RETURNING id, kedaluwarsa",
        )
        .bind(self.organisasi)
        .bind(token_hash)
        .bind(peran.0.teks())
        .bind(self.pelaku)
        .bind(penghuni)
        .fetch_one(&mut *self.tx)
        .await?;
        sqlx::query(
            "INSERT INTO undangan_properti (organisasi_id, undangan_id, properti_id)
             SELECT DISTINCT $1::uuid, $2::uuid, p FROM unnest($3::uuid[]) AS p",
        )
        .bind(self.organisasi)
        .bind(id)
        .bind(properti)
        .execute(&mut *self.tx)
        .await?;
        self.catat("undangan_dibuat", peran.0.teks()).await?;
        Ok((id, kedaluwarsa.to_jiff()))
    }

    /// Salah bila undangannya tidak ada, sudah tidak berlaku, atau buatan orang lain.
    pub async fn batalkan_undangan(
        &mut self,
        id: Uuid,
        pembuat: Option<Uuid>,
    ) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE undangan SET dibatalkan_pada = now()
             WHERE id = $1 AND dipakai_pada IS NULL AND dibatalkan_pada IS NULL
               AND ($2::uuid IS NULL OR dibuat_oleh = $2)",
        )
        .bind(id)
        .bind(pembuat)
        .execute(&mut *self.tx)
        .await?;
        if hasil.rows_affected() == 0 {
            return Ok(false);
        }
        self.catat("undangan_dibatalkan", "").await?;
        Ok(true)
    }
}
