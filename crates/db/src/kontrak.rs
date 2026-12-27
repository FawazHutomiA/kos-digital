//! Penghuni dan kontraknya.
//!
//! Perubahan kontrak mengunci propertinya lebih dulu, sama seperti perubahan
//! kamar. Indeks `kontrak_aktif_unik` tetap menolak dua kontrak aktif di satu
//! kamar walaupun penguncian itu terlewat.

use std::collections::HashMap;

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use kos_domain::kontrak::Status;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    kos::{JenisDb, Tanggal, tidak_dikenal},
    ruang::Ruang,
};

/// Bagian data yang boleh dilihat pelaku.
#[derive(Debug, Clone, Copy)]
pub enum Lingkup {
    Semua,
    /// Properti yang ditugaskan kepada anggota ini.
    Tugas(Uuid),
    /// Kontrak milik anggota ini sendiri.
    Sendiri(Uuid),
}

impl Lingkup {
    pub(crate) fn tugas(self) -> Option<Uuid> {
        match self {
            Self::Tugas(id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn sendiri(self) -> Option<Uuid> {
        match self {
            Self::Sendiri(id) => Some(id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusDb(pub Status);

impl TryFrom<String> for StatusDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        Status::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, FromRow)]
pub struct Kontrak {
    pub id: Uuid,
    pub penghuni_id: Uuid,
    pub nama: String,
    pub properti_id: Uuid,
    pub kamar_id: Uuid,
    pub nomor: String,
    #[sqlx(try_from = "String")]
    pub status: StatusDb,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub mulai: Date,
    #[sqlx(try_from = "Tanggal")]
    pub sampai: Option<Date>,
    pub tanggal_tagih: i16,
    /// Awal periode pertama yang ditagih. Kosong bila belum ditentukan.
    #[sqlx(try_from = "Tanggal")]
    pub tagih_sejak: Option<Date>,
    pub jaminan: i64,
    #[sqlx(try_from = "Tanggal")]
    pub rencana_keluar: Option<Date>,
    #[sqlx(try_from = "Tanggal")]
    pub berakhir: Option<Date>,
    pub alasan_batal: Option<String>,
    pub dibuat_oleh: Uuid,
    pub pembuat: String,
}

#[derive(Debug, FromRow)]
pub struct Penghuni {
    pub id: Uuid,
    pub nama: String,
    /// Kosong bila datanya sudah dihapus.
    pub nomor_hp: Option<String>,
    pub wali_nama: Option<String>,
    pub wali_nomor_hp: Option<String>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub persetujuan_pada: Timestamp,
    /// Akunnya masih bisa membuka kos ini.
    pub punya_akun: bool,
    /// Ia sudah menghapus akunnya dan meminta datanya di sini ikut dihapus.
    pub minta_hapus: bool,
}

/// Isian penghuni yang sudah diperiksa. Wali berisi nama dan nomor HP.
#[derive(Debug, Clone)]
pub struct IsiPenghuni {
    pub nama: String,
    pub nomor_hp: String,
    pub wali: Option<(String, String)>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Ketentuan {
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub berlaku: Date,
    pub kamar_id: Uuid,
    pub nomor: String,
    pub harga: i64,
    pub periode_bulan: i16,
}

/// Isian kontrak yang sudah diperiksa.
#[derive(Debug, Clone)]
pub struct IsiKontrak {
    pub kamar: Uuid,
    pub mulai: Date,
    pub sampai: Option<Date>,
    pub tanggal_tagih: i16,
    pub tagih_sejak: Date,
    pub jaminan: i64,
    pub harga: i64,
    pub periode_bulan: i16,
}

/// Penghuni sebuah kamar saat ini, atau yang akan masuk.
#[derive(Debug, FromRow)]
pub struct Hunian {
    pub kontrak: Uuid,
    pub kamar_id: Uuid,
    pub nama: String,
    /// Akun penghuninya, bila sudah tersambung.
    pub keanggotaan_id: Option<Uuid>,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub mulai: Date,
    #[sqlx(try_from = "Tanggal")]
    pub rencana_keluar: Option<Date>,
}

#[derive(Debug, FromRow)]
pub struct Pemeriksaan {
    #[sqlx(try_from = "String")]
    pub jenis: JenisDb,
    pub kondisi: String,
    pub biaya: i64,
}

const KONTRAK: &str = "SELECT k.id, k.penghuni_id, p.nama, m.properti_id, k.kamar_id, m.nomor,
        k.status::text AS status, k.mulai, k.sampai, k.tanggal_tagih, k.tagih_sejak, k.jaminan, k.rencana_keluar,
        k.berakhir, k.alasan_batal, k.dibuat_oleh, u.nama AS pembuat
    FROM kontrak k
    JOIN penghuni p ON p.id = k.penghuni_id
    JOIN kamar m ON m.id = k.kamar_id
    JOIN pengguna u ON u.id = k.dibuat_oleh
    WHERE ($1::uuid IS NULL OR EXISTS (
              SELECT FROM penugasan t WHERE t.properti_id = m.properti_id AND t.keanggotaan_id = $1))
      -- Penghuni tidak melihat usulan dan kontrak yang batal.
      AND ($2::uuid IS NULL OR (p.keanggotaan_id = $2 AND k.status IN ('aktif', 'selesai')))";

const KETENTUAN: &str =
    "SELECT t.berlaku, t.kamar_id, m.nomor, t.harga, t.periode_bulan, t.kontrak_id
    FROM ketentuan_kontrak t JOIN kamar m ON m.id = t.kamar_id";

impl Ruang {
    /// Yang terbaru lebih dulu.
    pub async fn daftar_kontrak(&mut self, lingkup: Lingkup) -> Result<Vec<Kontrak>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{KONTRAK} ORDER BY k.mulai DESC, k.id DESC"
        )))
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn satu_kontrak(
        &mut self,
        id: Uuid,
        lingkup: Lingkup,
    ) -> Result<Option<Kontrak>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{KONTRAK} AND k.id = $3")))
            .bind(lingkup.tugas())
            .bind(lingkup.sendiri())
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Kontrak aktif di satu properti, paling banyak satu untuk setiap kamar.
    pub async fn hunian(&mut self, properti: Uuid) -> Result<Vec<Hunian>, sqlx::Error> {
        sqlx::query_as(
            "SELECT k.id AS kontrak, k.kamar_id, p.nama, p.keanggotaan_id, k.mulai, k.rencana_keluar
             FROM kontrak k
             JOIN penghuni p ON p.id = k.penghuni_id
             JOIN kamar m ON m.id = k.kamar_id
             WHERE m.properti_id = $1 AND k.status = 'aktif'",
        )
        .bind(properti)
        .fetch_all(self.koneksi())
        .await
    }

    /// Masih ada kontrak aktif atau usulan yang menunggu di kamar ini.
    pub async fn kamar_dipakai(&mut self, kamar: Uuid) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM kontrak WHERE kamar_id = $1 AND status IN ('aktif', 'usulan'))",
        )
        .bind(kamar)
        .fetch_one(self.koneksi())
        .await
    }

    // ── Penghuni ────────────────────────────────────────────────────────────

    /// Penghuni yang punya kontrak di dalam lingkup pelaku.
    pub async fn satu_penghuni(
        &mut self,
        id: Uuid,
        lingkup: Lingkup,
    ) -> Result<Option<Penghuni>, sqlx::Error> {
        sqlx::query_as(
            "SELECT p.id, p.nama, p.nomor_hp, p.wali_nama, p.wali_nomor_hp, p.persetujuan_pada,
                    p.minta_hapus_pada IS NOT NULL AS minta_hapus,
                    EXISTS (SELECT FROM keanggotaan a
                            WHERE a.id = p.keanggotaan_id AND a.dicabut_pada IS NULL) AS punya_akun
             FROM penghuni p
             WHERE p.id = $1
               AND ($2::uuid IS NULL OR EXISTS (
                   SELECT FROM kontrak k JOIN kamar m ON m.id = k.kamar_id
                   JOIN penugasan t ON t.properti_id = m.properti_id
                   WHERE k.penghuni_id = p.id AND t.keanggotaan_id = $2))
               AND ($3::uuid IS NULL OR p.keanggotaan_id = $3)",
        )
        .bind(id)
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .fetch_optional(self.koneksi())
        .await
    }

    pub async fn buat_penghuni(
        &mut self,
        isi: &IsiPenghuni,
        versi: i16,
    ) -> Result<Uuid, sqlx::Error> {
        let (wali_nama, wali_nomor) = isi.wali.clone().unzip();
        sqlx::query_scalar(
            "INSERT INTO penghuni (organisasi_id, nama, nomor_hp, wali_nama, wali_nomor_hp, persetujuan_versi)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(&isi.nama)
        .bind(&isi.nomor_hp)
        .bind(wali_nama)
        .bind(wali_nomor)
        .bind(versi)
        .fetch_one(self.koneksi())
        .await
    }

    /// Penghuni dengan salah satu nomor HP ini, dari yang terlama.
    pub async fn penghuni_bernomor(
        &mut self,
        nomor_hp: &[String],
    ) -> Result<Vec<(Uuid, String, String)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, nama, nomor_hp FROM penghuni WHERE nomor_hp = ANY($1) ORDER BY id",
        )
        .bind(nomor_hp)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn atur_penghuni(&mut self, id: Uuid, isi: &IsiPenghuni) -> Result<(), sqlx::Error> {
        let (wali_nama, wali_nomor) = isi.wali.clone().unzip();
        sqlx::query(
            "UPDATE penghuni SET nama = $2, nomor_hp = $3, wali_nama = $4, wali_nomor_hp = $5 WHERE id = $1",
        )
        .bind(id)
        .bind(&isi.nama)
        .bind(&isi.nomor_hp)
        .bind(wali_nama)
        .bind(wali_nomor)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    // ── Kontrak ─────────────────────────────────────────────────────────────

    pub async fn buat_kontrak(
        &mut self,
        penghuni: Uuid,
        isi: &IsiKontrak,
        status: Status,
    ) -> Result<Uuid, sqlx::Error> {
        let id = sqlx::query_scalar(
            "INSERT INTO kontrak (organisasi_id, penghuni_id, kamar_id, status, mulai, sampai,
                                  tanggal_tagih, tagih_sejak, jaminan, dibuat_oleh)
             VALUES ($1, $2, $3, $4::text::status_kontrak, $5, $6, $7, $8, $9, $10) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(penghuni)
        .bind(isi.kamar)
        .bind(status.teks())
        .bind(isi.mulai.to_sqlx())
        .bind(isi.sampai.map(ToSqlx::to_sqlx))
        .bind(isi.tanggal_tagih)
        .bind(isi.tagih_sejak.to_sqlx())
        .bind(isi.jaminan)
        .bind(self.pelaku)
        .fetch_one(self.koneksi())
        .await?;
        self.ganti_ketentuan(id, isi.mulai, isi.kamar, isi.harga, isi.periode_bulan)
            .await?;
        Ok(id)
    }

    /// Semua ketentuan satu kontrak, dari yang terlama.
    pub async fn ketentuan(&mut self, kontrak: Uuid) -> Result<Vec<Ketentuan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{KETENTUAN} WHERE t.kontrak_id = $1 ORDER BY t.berlaku"
        )))
        .bind(kontrak)
        .fetch_all(self.koneksi())
        .await
    }

    /// Ketentuan semua kontrak di organisasi ini, menurut ID kontraknya.
    pub async fn semua_ketentuan(&mut self) -> Result<HashMap<Uuid, Vec<Ketentuan>>, sqlx::Error> {
        #[derive(FromRow)]
        struct Baris {
            kontrak_id: Uuid,
            #[sqlx(flatten)]
            isi: Ketentuan,
        }
        let baris: Vec<Baris> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{KETENTUAN} ORDER BY t.kontrak_id, t.berlaku"
        )))
        .fetch_all(self.koneksi())
        .await?;
        let mut hasil: HashMap<Uuid, Vec<Ketentuan>> = HashMap::new();
        for b in baris {
            hasil.entry(b.kontrak_id).or_default().push(b.isi);
        }
        Ok(hasil)
    }

    /// Menggantikan semua ketentuan yang berlaku mulai tanggal itu dan sesudahnya.
    pub async fn ganti_ketentuan(
        &mut self,
        kontrak: Uuid,
        berlaku: Date,
        kamar: Uuid,
        harga: i64,
        periode_bulan: i16,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM ketentuan_kontrak WHERE kontrak_id = $1 AND berlaku >= $2")
            .bind(kontrak)
            .bind(berlaku.to_sqlx())
            .execute(self.koneksi())
            .await?;
        sqlx::query(
            "INSERT INTO ketentuan_kontrak (organisasi_id, kontrak_id, berlaku, kamar_id, harga, periode_bulan)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(self.organisasi)
        .bind(kontrak)
        .bind(berlaku.to_sqlx())
        .bind(kamar)
        .bind(harga)
        .bind(periode_bulan)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn setujui_kontrak(&mut self, id: Uuid, jaminan: i64) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET status = 'aktif', jaminan = $2 WHERE id = $1")
            .bind(id)
            .bind(jaminan)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn batalkan_kontrak(&mut self, id: Uuid, alasan: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET status = 'batal', alasan_batal = $2 WHERE id = $1")
            .bind(id)
            .bind(alasan)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn atur_masa_kontrak(
        &mut self,
        id: Uuid,
        sampai: Option<Date>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET sampai = $2, rencana_keluar = NULL WHERE id = $1")
            .bind(id)
            .bind(sampai.map(ToSqlx::to_sqlx))
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn pindahkan_kontrak(&mut self, id: Uuid, kamar: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET kamar_id = $2 WHERE id = $1")
            .bind(id)
            .bind(kamar)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn atur_jaminan(&mut self, id: Uuid, jaminan: i64) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET jaminan = $2 WHERE id = $1")
            .bind(id)
            .bind(jaminan)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn rencanakan_keluar(
        &mut self,
        id: Uuid,
        tanggal: Option<Date>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET rencana_keluar = $2 WHERE id = $1")
            .bind(id)
            .bind(tanggal.map(ToSqlx::to_sqlx))
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    // ── Keluar ──────────────────────────────────────────────────────────────

    /// Ketentuan yang belum sempat berlaku dibuang. Yang lain tetap tersimpan.
    pub async fn akhiri_kontrak(
        &mut self,
        id: Uuid,
        tanggal: Date,
        barang: &[(Uuid, &'static str, i64)],
        potongan: &[(String, i64)],
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kontrak SET status = 'selesai', berakhir = $2 WHERE id = $1")
            .bind(id)
            .bind(tanggal.to_sqlx())
            .execute(self.koneksi())
            .await?;
        sqlx::query("DELETE FROM ketentuan_kontrak WHERE kontrak_id = $1 AND berlaku > $2")
            .bind(id)
            .bind(tanggal.to_sqlx())
            .execute(self.koneksi())
            .await?;
        for (barang, kondisi, biaya) in barang {
            sqlx::query(
                "INSERT INTO pemeriksaan_barang (organisasi_id, kontrak_id, barang_id, kondisi, biaya)
                 VALUES ($1, $2, $3, $4::text::kondisi_barang, $5)",
            )
            .bind(self.organisasi)
            .bind(id)
            .bind(barang)
            .bind(kondisi)
            .bind(biaya)
            .execute(self.koneksi())
            .await?;
        }
        for (keterangan, jumlah) in potongan {
            sqlx::query(
                "INSERT INTO potongan_jaminan (organisasi_id, kontrak_id, keterangan, jumlah)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(self.organisasi)
            .bind(id)
            .bind(keterangan)
            .bind(jumlah)
            .execute(self.koneksi())
            .await?;
        }
        Ok(())
    }

    pub async fn pemeriksaan(&mut self, kontrak: Uuid) -> Result<Vec<Pemeriksaan>, sqlx::Error> {
        sqlx::query_as(
            "SELECT b.jenis::text AS jenis, p.kondisi::text AS kondisi, p.biaya
             FROM pemeriksaan_barang p JOIN barang b ON b.id = p.barang_id
             WHERE p.kontrak_id = $1 ORDER BY b.jenis",
        )
        .bind(kontrak)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn potongan(&mut self, kontrak: Uuid) -> Result<Vec<(String, i64)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT keterangan, jumlah FROM potongan_jaminan WHERE kontrak_id = $1 ORDER BY id",
        )
        .bind(kontrak)
        .fetch_all(self.koneksi())
        .await
    }
}
