//! Keluhan, servis, dan pengeluaran.

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use kos_domain::{kos::JenisBarang, perawatan::StatusKeluhan};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    kontrak::Lingkup,
    kos::{JenisDb, tidak_dikenal},
    ruang::Ruang,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusKeluhanDb(pub StatusKeluhan);

impl TryFrom<String> for StatusKeluhanDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        StatusKeluhan::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, FromRow)]
pub struct Keluhan {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nama_properti: String,
    /// Kosong untuk area bersama.
    pub kamar_id: Option<Uuid>,
    pub nomor: Option<String>,
    pub barang_id: Option<Uuid>,
    pub jenis: Option<String>,
    pub pelapor_id: Uuid,
    pub pelapor: String,
    pub kunci: Uuid,
    pub isi: String,
    #[sqlx(try_from = "String")]
    pub status: StatusKeluhanDb,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub berubah_pada: Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    pub foto: Vec<Uuid>,
}

#[derive(Debug, FromRow)]
pub struct LogKeluhan {
    pub pelaku: String,
    #[sqlx(try_from = "String")]
    pub status: StatusKeluhanDb,
    pub catatan: Option<String>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub waktu: Timestamp,
}

/// Isian keluhan yang sudah diperiksa.
#[derive(Debug)]
pub struct IsiKeluhan {
    pub properti: Uuid,
    pub kamar: Option<Uuid>,
    pub barang: Option<Uuid>,
    pub kunci: Uuid,
    pub isi: String,
    pub foto: Vec<Uuid>,
}

#[derive(Debug, FromRow)]
pub struct Pengeluaran {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nama_properti: String,
    pub kategori: String,
    pub kamar_id: Option<Uuid>,
    pub nomor: Option<String>,
    pub barang_id: Option<Uuid>,
    pub jenis: Option<String>,
    pub keluhan_id: Option<Uuid>,
    pub kunci: Uuid,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub tanggal: Date,
    pub jumlah: i64,
    pub catatan: String,
    pub berkas_id: Option<Uuid>,
    pub dicatat_oleh: Uuid,
    pub pencatat: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dicatat_pada: Timestamp,
    pub alasan_batal: Option<String>,
}

/// Barang yang diservis, untuk pengeluaran berkategori servis.
#[derive(Debug, Clone, Copy)]
pub struct Diservis {
    pub kamar: Uuid,
    pub barang: Uuid,
    pub keluhan: Option<Uuid>,
}

#[derive(Debug)]
pub struct IsiPengeluaran {
    pub properti: Uuid,
    pub kategori: &'static str,
    pub servis: Option<Diservis>,
    pub kunci: Uuid,
    pub tanggal: Date,
    pub jumlah: i64,
    pub catatan: String,
    pub berkas: Option<Uuid>,
}

/// Barang terpasang yang pernah diservis.
#[derive(Debug, FromRow)]
pub struct BarangDiservis {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nama_properti: String,
    pub kamar_id: Uuid,
    pub nomor: String,
    #[sqlx(try_from = "String")]
    pub jenis: JenisDb,
}

const KELUHAN: &str = "SELECT q.id, q.properti_id, r.nama AS nama_properti, q.kamar_id, m.nomor,
        q.barang_id, b.jenis::text AS jenis, q.pelapor_id, u.nama AS pelapor, q.kunci, q.isi,
        q.status::text AS status, q.berubah_pada, q.dibuat_pada,
        ARRAY(SELECT f.berkas_id FROM keluhan_foto f WHERE f.keluhan_id = q.id ORDER BY f.berkas_id) AS foto
    FROM keluhan q
    JOIN properti r ON r.id = q.properti_id
    JOIN pengguna u ON u.id = q.pelapor_id
    LEFT JOIN kamar m ON m.id = q.kamar_id
    LEFT JOIN barang b ON b.id = q.barang_id
    WHERE ($1::uuid IS NULL OR EXISTS (
              SELECT FROM penugasan t WHERE t.properti_id = q.properti_id AND t.keanggotaan_id = $1))
      AND ($2::uuid IS NULL OR q.pelapor_id = (SELECT a.pengguna_id FROM keanggotaan a WHERE a.id = $2))";

const PENGELUARAN: &str = "SELECT x.id, x.properti_id, r.nama AS nama_properti,
        x.kategori::text AS kategori, x.kamar_id, m.nomor, x.barang_id, b.jenis::text AS jenis,
        x.keluhan_id, x.kunci, x.tanggal, x.jumlah, x.catatan, x.berkas_id, x.dicatat_oleh,
        u.nama AS pencatat, x.dicatat_pada, x.alasan_batal
    FROM pengeluaran x
    JOIN properti r ON r.id = x.properti_id
    JOIN pengguna u ON u.id = x.dicatat_oleh
    LEFT JOIN kamar m ON m.id = x.kamar_id
    LEFT JOIN barang b ON b.id = x.barang_id
    WHERE ($1::uuid IS NULL OR EXISTS (
              SELECT FROM penugasan t WHERE t.properti_id = x.properti_id AND t.keanggotaan_id = $1))";

impl Ruang {
    // ── Keluhan ─────────────────────────────────────────────────────────────

    /// Yang belum selesai lebih dulu dari yang terlama, lalu 50 yang terakhir selesai.
    pub async fn daftar_keluhan(&mut self, lingkup: Lingkup) -> Result<Vec<Keluhan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "(SELECT * FROM ({KELUHAN} AND q.status <> 'selesai') a ORDER BY a.id LIMIT 500)
             UNION ALL
             (SELECT * FROM ({KELUHAN} AND q.status = 'selesai') a ORDER BY a.berubah_pada DESC LIMIT 50)"
        )))
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn satu_keluhan(
        &mut self,
        id: Uuid,
        lingkup: Lingkup,
    ) -> Result<Option<Keluhan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{KELUHAN} AND q.id = $3")))
            .bind(lingkup.tugas())
            .bind(lingkup.sendiri())
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    pub async fn keluhan_berkunci(&mut self, kunci: Uuid) -> Result<Option<Keluhan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{KELUHAN} AND q.kunci = $3")))
            .bind(None::<Uuid>)
            .bind(None::<Uuid>)
            .bind(kunci)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Kunci satu keluhan sampai transaksi selesai.
    pub async fn kunci_keluhan(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT FROM keluhan WHERE id = $1 FOR UPDATE")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn log_keluhan(&mut self, keluhan: Uuid) -> Result<Vec<LogKeluhan>, sqlx::Error> {
        sqlx::query_as(
            "SELECT u.nama AS pelaku, l.status::text AS status, l.catatan, l.waktu
             FROM keluhan_log l JOIN pengguna u ON u.id = l.pelaku_id
             WHERE l.keluhan_id = $1 ORDER BY l.waktu, l.id",
        )
        .bind(keluhan)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn buat_keluhan(&mut self, isi: &IsiKeluhan) -> Result<Uuid, sqlx::Error> {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO keluhan (organisasi_id, properti_id, kamar_id, barang_id, pelapor_id, kunci, isi)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(isi.properti)
        .bind(isi.kamar)
        .bind(isi.barang)
        .bind(self.pelaku)
        .bind(isi.kunci)
        .bind(&isi.isi)
        .fetch_one(self.koneksi())
        .await?;
        sqlx::query(
            "INSERT INTO keluhan_foto (organisasi_id, keluhan_id, berkas_id)
             SELECT $1, $2, f FROM unnest($3::uuid[]) AS f",
        )
        .bind(self.organisasi)
        .bind(id)
        .bind(&isi.foto)
        .execute(self.koneksi())
        .await?;
        self.catat_log(id, StatusKeluhan::Baru, None).await?;
        Ok(id)
    }

    pub async fn ubah_keluhan(
        &mut self,
        id: Uuid,
        status: StatusKeluhan,
        catatan: Option<&str>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE keluhan SET status = $2::text::status_keluhan, berubah_pada = now() WHERE id = $1",
        )
        .bind(id)
        .bind(status.teks())
        .execute(self.koneksi())
        .await?;
        self.catat_log(id, status, catatan).await
    }

    async fn catat_log(
        &mut self,
        keluhan: Uuid,
        status: StatusKeluhan,
        catatan: Option<&str>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO keluhan_log (organisasi_id, keluhan_id, pelaku_id, status, catatan)
             VALUES ($1, $2, $3, $4::text::status_keluhan, $5)",
        )
        .bind(self.organisasi)
        .bind(keluhan)
        .bind(self.pelaku)
        .bind(status.teks())
        .bind(catatan)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Jumlah keluhan pelaku yang belum selesai.
    pub async fn keluhan_terbuka_saya(&mut self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM keluhan WHERE pelapor_id = $1 AND status <> 'selesai'",
        )
        .bind(self.pelaku)
        .fetch_one(self.koneksi())
        .await
    }

    /// Kamar dan jumlah keluhannya yang belum selesai. `sendiri` membatasi ke laporan pelaku.
    pub async fn keluhan_kamar(
        &mut self,
        properti: Uuid,
        sendiri: bool,
    ) -> Result<Vec<(Uuid, i64)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT kamar_id, count(*) FROM keluhan
             WHERE properti_id = $1 AND kamar_id IS NOT NULL AND status <> 'selesai'
               AND (NOT $2 OR pelapor_id = $3)
             GROUP BY kamar_id",
        )
        .bind(properti)
        .bind(sendiri)
        .bind(self.pelaku)
        .fetch_all(self.koneksi())
        .await
    }

    // ── Pengeluaran ─────────────────────────────────────────────────────────

    /// Termasuk yang dibatalkan, dari yang terbaru. `ke` tidak ikut.
    pub async fn daftar_pengeluaran(
        &mut self,
        dari: Date,
        ke: Date,
    ) -> Result<Vec<Pengeluaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PENGELUARAN} AND x.tanggal >= $2 AND x.tanggal < $3 ORDER BY x.tanggal DESC, x.id DESC"
        )))
        .bind(None::<Uuid>)
        .bind(dari.to_sqlx())
        .bind(ke.to_sqlx())
        .fetch_all(self.koneksi())
        .await
    }

    /// `anggota` membatasi ke properti yang ditugaskan kepadanya.
    pub async fn satu_pengeluaran(
        &mut self,
        id: Uuid,
        anggota: Option<Uuid>,
    ) -> Result<Option<Pengeluaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PENGELUARAN} AND x.id = $2")))
            .bind(anggota)
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    pub async fn pengeluaran_berkunci(
        &mut self,
        kunci: Uuid,
    ) -> Result<Option<Pengeluaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PENGELUARAN} AND x.kunci = $2"
        )))
        .bind(None::<Uuid>)
        .bind(kunci)
        .fetch_optional(self.koneksi())
        .await
    }

    /// Servis yang tidak dibatalkan untuk barang-barang ini, dari yang terbaru.
    pub async fn servis(&mut self, barang: &[Uuid]) -> Result<Vec<Pengeluaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PENGELUARAN} AND x.barang_id = ANY($2) AND x.dibatalkan_pada IS NULL
             ORDER BY x.tanggal DESC, x.id DESC"
        )))
        .bind(None::<Uuid>)
        .bind(barang)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn servis_keluhan(&mut self, keluhan: Uuid) -> Result<Vec<Pengeluaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PENGELUARAN} AND x.keluhan_id = $2 AND x.dibatalkan_pada IS NULL
             ORDER BY x.tanggal DESC, x.id DESC"
        )))
        .bind(None::<Uuid>)
        .bind(keluhan)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn catat_pengeluaran(&mut self, isi: &IsiPengeluaran) -> Result<Uuid, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO pengeluaran (organisasi_id, properti_id, kategori, kamar_id, barang_id, keluhan_id,
                                      kunci, tanggal, jumlah, catatan, berkas_id, dicatat_oleh)
             VALUES ($1, $2, $3::text::kategori_pengeluaran, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             RETURNING id",
        )
        .bind(self.organisasi)
        .bind(isi.properti)
        .bind(isi.kategori)
        .bind(isi.servis.map(|s| s.kamar))
        .bind(isi.servis.map(|s| s.barang))
        .bind(isi.servis.and_then(|s| s.keluhan))
        .bind(isi.kunci)
        .bind(isi.tanggal.to_sqlx())
        .bind(isi.jumlah)
        .bind(&isi.catatan)
        .bind(isi.berkas)
        .bind(self.pelaku)
        .fetch_one(self.koneksi())
        .await
    }

    /// Salah bila sudah dibatalkan sebelumnya.
    pub async fn batalkan_pengeluaran(
        &mut self,
        id: Uuid,
        alasan: &str,
    ) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE pengeluaran SET dibatalkan_oleh = $2, dibatalkan_pada = now(), alasan_batal = $3
             WHERE id = $1 AND dibatalkan_pada IS NULL",
        )
        .bind(id)
        .bind(self.pelaku)
        .bind(alasan)
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected() == 1)
    }

    // ── Saran ganti ─────────────────────────────────────────────────────────

    pub async fn harga_barang(
        &mut self,
        properti: Option<Uuid>,
    ) -> Result<Vec<(Uuid, JenisBarang, i64)>, sqlx::Error> {
        let baris: Vec<(Uuid, String, i64)> = sqlx::query_as(
            "SELECT properti_id, jenis::text, harga FROM harga_barang
             WHERE $1::uuid IS NULL OR properti_id = $1 ORDER BY jenis",
        )
        .bind(properti)
        .fetch_all(self.koneksi())
        .await?;
        baris
            .into_iter()
            .map(|(p, jenis, harga)| Ok((p, JenisDb::try_from(jenis)?.0, harga)))
            .collect()
    }

    /// Mengganti seluruh daftar harga satu properti.
    pub async fn atur_harga_barang(
        &mut self,
        properti: Uuid,
        harga: &[(JenisBarang, i64)],
    ) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM harga_barang WHERE properti_id = $1")
            .bind(properti)
            .execute(self.koneksi())
            .await?;
        let (jenis, harga): (Vec<&str>, Vec<i64>) =
            harga.iter().map(|(j, h)| (j.teks(), *h)).unzip();
        sqlx::query(
            "INSERT INTO harga_barang (organisasi_id, properti_id, jenis, harga)
             SELECT $1, $2, j::jenis_barang, h FROM unnest($3::text[], $4::bigint[]) AS d (j, h)",
        )
        .bind(self.organisasi)
        .bind(properti)
        .bind(jenis)
        .bind(harga)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Barang terpasang di kamar aktif yang pernah diservis.
    pub async fn barang_diservis(
        &mut self,
        anggota: Option<Uuid>,
    ) -> Result<Vec<BarangDiservis>, sqlx::Error> {
        sqlx::query_as(
            "SELECT b.id, m.properti_id, r.nama AS nama_properti, m.id AS kamar_id, m.nomor,
                    b.jenis::text AS jenis
             FROM barang b JOIN kamar m ON m.id = b.kamar_id JOIN properti r ON r.id = m.properti_id
             WHERE b.dilepas IS NULL AND m.diarsipkan_pada IS NULL
               AND EXISTS (SELECT FROM pengeluaran x WHERE x.barang_id = b.id AND x.dibatalkan_pada IS NULL)
               AND ($1::uuid IS NULL OR EXISTS (
                    SELECT FROM penugasan t WHERE t.properti_id = m.properti_id AND t.keanggotaan_id = $1))
             ORDER BY r.nama, length(m.nomor), m.nomor, b.jenis",
        )
        .bind(anggota)
        .fetch_all(self.koneksi())
        .await
    }
}
