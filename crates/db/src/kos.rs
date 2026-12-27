//! Bangunan: properti, tipe kamar, kamar, dan barang.
//!
//! Perubahan susunan kamar mengunci propertinya lebih dulu, supaya batas jumlah
//! kamar dan lantai tetap benar walaupun dua permintaan datang bersamaan.

use std::collections::HashMap;

use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use kos_domain::kos::{JenisBarang, Zona};
use sqlx::FromRow;
use uuid::Uuid;

use crate::ruang::Ruang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZonaDb(pub Zona);

impl TryFrom<String> for ZonaDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        Zona::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JenisDb(pub JenisBarang);

impl TryFrom<String> for JenisDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        JenisBarang::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaftarJenis(pub Vec<JenisBarang>);

impl TryFrom<Vec<String>> for DaftarJenis {
    type Error = sqlx::Error;

    fn try_from(teks: Vec<String>) -> Result<Self, sqlx::Error> {
        teks.into_iter()
            .map(|t| JenisDb::try_from(t).map(|j| j.0))
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

pub(crate) fn tidak_dikenal(teks: &str) -> sqlx::Error {
    sqlx::Error::Decode(format!("nilai tidak dikenal: {teks}").into())
}

#[derive(Debug, FromRow)]
pub struct Bangunan {
    pub id: Uuid,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub zona_waktu: ZonaDb,
    pub jumlah_lantai: i16,
    pub tenggang_hari: i16,
    pub denda_per_hari: i64,
    pub denda_maks: i64,
    /// Petunjuk pembayaran untuk penghuni, misalnya nomor rekening.
    pub cara_bayar: String,
    /// Hari pengingat tagihan, dihitung dari jatuh tempo.
    pub ingatkan_hari: Vec<i16>,
    /// Jam pengingat di lokasi kos.
    pub ingatkan_jam: i16,
}

const BANGUNAN: &str = "SELECT id, nama, zona_waktu::text AS zona_waktu, jumlah_lantai,
        tenggang_hari, denda_per_hari, denda_maks, cara_bayar, ingatkan_hari, ingatkan_jam
    FROM properti p";

#[derive(Debug, FromRow)]
pub struct TipeKamar {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nama: String,
    pub lebar_cm: i32,
    pub panjang_cm: i32,
    pub harga: i64,
    #[sqlx(try_from = "Vec<String>")]
    pub barang: DaftarJenis,
}

#[derive(Debug, FromRow)]
pub struct Kamar {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub tipe_id: Uuid,
    pub nomor: String,
    pub lantai: i16,
    pub harga_khusus: Option<i64>,
    pub diarsipkan: bool,
}

#[derive(Debug, FromRow)]
pub struct Barang {
    pub id: Uuid,
    pub kamar_id: Uuid,
    #[sqlx(try_from = "String")]
    pub jenis: JenisDb,
    #[sqlx(try_from = "Tanggal")]
    pub dipasang: Option<Date>,
    #[sqlx(try_from = "Tanggal")]
    pub dilepas: Option<Date>,
}

#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Tanggal(Option<jiff_sqlx::Date>);

impl From<Tanggal> for Option<Date> {
    fn from(t: Tanggal) -> Self {
        t.0.map(jiff_sqlx::Date::to_jiff)
    }
}

/// Isian tipe kamar yang sudah diperiksa.
#[derive(Debug, Clone)]
pub struct IsiTipe {
    pub nama: String,
    pub lebar_cm: i32,
    pub panjang_cm: i32,
    pub harga: i64,
    pub barang: Vec<JenisBarang>,
}

impl IsiTipe {
    fn jenis(&self) -> Vec<String> {
        self.barang.iter().map(|j| j.teks().to_owned()).collect()
    }
}

/// Isian kamar yang sudah diperiksa.
#[derive(Debug, Clone)]
pub struct IsiKamar {
    pub nomor: String,
    pub lantai: i16,
    pub tipe: Uuid,
    pub harga_khusus: Option<i64>,
}

const KAMAR: &str = "SELECT id, properti_id, tipe_id, nomor, lantai, harga_khusus,
        diarsipkan_pada IS NOT NULL AS diarsipkan FROM kamar";
const TIPE: &str = "SELECT id, properti_id, nama, lebar_cm, panjang_cm, harga,
        barang::text[] AS barang FROM tipe_kamar";
const BARANG: &str = "SELECT id, kamar_id, jenis::text AS jenis, dipasang, dilepas FROM barang";

impl Ruang {
    // ── Properti ────────────────────────────────────────────────────────────

    pub async fn buat_properti(
        &mut self,
        nama: &str,
        zona: Zona,
        jumlah_lantai: i16,
    ) -> Result<Uuid, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO properti (organisasi_id, nama, zona_waktu, jumlah_lantai)
             VALUES ($1, $2, $3::text::zona_waktu, $4) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(nama)
        .bind(zona.teks())
        .bind(jumlah_lantai)
        .fetch_one(self.koneksi())
        .await
    }

    /// `anggota` membatasi ke properti yang ditugaskan kepadanya.
    pub async fn bangunan(
        &mut self,
        id: Uuid,
        anggota: Option<Uuid>,
    ) -> Result<Option<Bangunan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{BANGUNAN} WHERE id = $1 AND ($2::uuid IS NULL OR EXISTS (
                 SELECT FROM penugasan t WHERE t.properti_id = p.id AND t.keanggotaan_id = $2
             ))"
        )))
        .bind(id)
        .bind(anggota)
        .fetch_optional(self.koneksi())
        .await
    }

    /// Zona waktu setiap properti di organisasi ini.
    pub async fn semua_zona(&mut self) -> Result<HashMap<Uuid, ZonaDb>, sqlx::Error> {
        let baris: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT id, zona_waktu::text FROM properti")
                .fetch_all(self.koneksi())
                .await?;
        baris
            .into_iter()
            .map(|(id, zona)| Ok((id, zona.try_into()?)))
            .collect()
    }

    /// Kunci properti sampai transaksi selesai. Wajib sebelum mengubah isinya.
    pub async fn kunci_bangunan(&mut self, id: Uuid) -> Result<Option<Bangunan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{BANGUNAN} WHERE id = $1 FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(self.koneksi())
        .await
    }

    pub async fn atur_properti(
        &mut self,
        id: Uuid,
        nama: &str,
        zona: Zona,
        jumlah_lantai: i16,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE properti SET nama = $2, zona_waktu = $3::text::zona_waktu, jumlah_lantai = $4
             WHERE id = $1",
        )
        .bind(id)
        .bind(nama)
        .bind(zona.teks())
        .bind(jumlah_lantai)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    // ── Tipe kamar ──────────────────────────────────────────────────────────

    pub async fn tipe_kamar(&mut self, properti: Uuid) -> Result<Vec<TipeKamar>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{TIPE} WHERE properti_id = $1 ORDER BY nama, id"
        )))
        .bind(properti)
        .fetch_all(self.koneksi())
        .await
    }

    pub async fn satu_tipe(&mut self, id: Uuid) -> Result<Option<TipeKamar>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{TIPE} WHERE id = $1")))
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    pub async fn buat_tipe(&mut self, properti: Uuid, isi: &IsiTipe) -> Result<Uuid, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO tipe_kamar (organisasi_id, properti_id, nama, lebar_cm, panjang_cm, harga, barang)
             VALUES ($1, $2, $3, $4, $5, $6, $7::text[]::jenis_barang[]) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(properti)
        .bind(&isi.nama)
        .bind(isi.lebar_cm)
        .bind(isi.panjang_cm)
        .bind(isi.harga)
        .bind(isi.jenis())
        .fetch_one(self.koneksi())
        .await
    }

    /// Barang di semua kamar aktif bertipe ini ikut disesuaikan.
    pub async fn atur_tipe(
        &mut self,
        id: Uuid,
        isi: &IsiTipe,
        hari_ini: Date,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE tipe_kamar SET nama = $2, lebar_cm = $3, panjang_cm = $4, harga = $5,
                    barang = $6::text[]::jenis_barang[] WHERE id = $1",
        )
        .bind(id)
        .bind(&isi.nama)
        .bind(isi.lebar_cm)
        .bind(isi.panjang_cm)
        .bind(isi.harga)
        .bind(isi.jenis())
        .execute(self.koneksi())
        .await?;
        let kamar: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM kamar WHERE tipe_id = $1 AND diarsipkan_pada IS NULL",
        )
        .bind(id)
        .fetch_all(self.koneksi())
        .await?;
        self.samakan_barang(&kamar, hari_ini).await
    }

    /// Salah bila masih ada kamar yang memakainya, termasuk kamar di arsip.
    pub async fn hapus_tipe(&mut self, id: Uuid) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "DELETE FROM tipe_kamar WHERE id = $1 AND NOT EXISTS (SELECT FROM kamar WHERE tipe_id = $1)",
        )
        .bind(id)
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected() == 1)
    }

    // ── Kamar ───────────────────────────────────────────────────────────────

    /// Semua kamar, termasuk yang diarsipkan, urut lantai lalu nomor.
    pub async fn kamar(&mut self, properti: Uuid) -> Result<Vec<Kamar>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{KAMAR} WHERE properti_id = $1 ORDER BY lantai, length(nomor), nomor, id"
        )))
        .bind(properti)
        .fetch_all(self.koneksi())
        .await
    }

    /// `anggota` membatasi ke properti yang ditugaskan kepadanya.
    pub async fn satu_kamar(
        &mut self,
        id: Uuid,
        anggota: Option<Uuid>,
    ) -> Result<Option<Kamar>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{KAMAR} WHERE id = $1 AND ($2::uuid IS NULL OR EXISTS (
                 SELECT FROM penugasan t WHERE t.properti_id = kamar.properti_id AND t.keanggotaan_id = $2
             ))"
        )))
        .bind(id)
        .bind(anggota)
        .fetch_optional(self.koneksi())
        .await
    }

    /// Kamar baru langsung berisi barang sesuai tipenya, tanpa tanggal pasang.
    pub async fn tambah_kamar(
        &mut self,
        properti: Uuid,
        tipe: Uuid,
        kamar: &[(i16, String)],
        hari_ini: Date,
    ) -> Result<Vec<Uuid>, sqlx::Error> {
        let (lantai, nomor): (Vec<i16>, Vec<String>) = kamar.iter().cloned().unzip();
        let id: Vec<Uuid> = sqlx::query_scalar(
            "INSERT INTO kamar (organisasi_id, properti_id, tipe_id, lantai, nomor)
             SELECT $1, $2, $3, l, n FROM unnest($4::smallint[], $5::text[]) AS k (l, n)
             RETURNING id",
        )
        .bind(self.organisasi)
        .bind(properti)
        .bind(tipe)
        .bind(lantai)
        .bind(nomor)
        .fetch_all(self.koneksi())
        .await?;
        self.samakan_barang(&id, hari_ini).await?;
        Ok(id)
    }

    /// Harga khusus beberapa kamar sekaligus.
    pub async fn atur_harga_khusus(&mut self, harga: &[(Uuid, i64)]) -> Result<(), sqlx::Error> {
        let (kamar, harga): (Vec<Uuid>, Vec<i64>) = harga.iter().copied().unzip();
        sqlx::query(
            "UPDATE kamar k SET harga_khusus = h.harga
             FROM unnest($1::uuid[], $2::bigint[]) AS h (id, harga) WHERE k.id = h.id",
        )
        .bind(kamar)
        .bind(harga)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn atur_kamar(
        &mut self,
        id: Uuid,
        isi: &IsiKamar,
        hari_ini: Date,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE kamar SET nomor = $2, lantai = $3, tipe_id = $4, harga_khusus = $5 WHERE id = $1",
        )
        .bind(id)
        .bind(&isi.nomor)
        .bind(isi.lantai)
        .bind(isi.tipe)
        .bind(isi.harga_khusus)
        .execute(self.koneksi())
        .await?;
        self.samakan_barang(&[id], hari_ini).await
    }

    pub async fn arsipkan_kamar(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kamar SET diarsipkan_pada = now() WHERE id = $1")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    /// Tipenya mungkin berubah selama kamar diarsipkan, jadi barangnya disamakan lagi.
    pub async fn pulihkan_kamar(&mut self, id: Uuid, hari_ini: Date) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE kamar SET diarsipkan_pada = NULL WHERE id = $1")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        self.samakan_barang(&[id], hari_ini).await
    }

    // ── Barang ──────────────────────────────────────────────────────────────

    /// Barang terpasang lebih dulu, lalu yang sudah dilepas dari yang terbaru.
    pub async fn barang(&mut self, kamar: Uuid) -> Result<Vec<Barang>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{BARANG} WHERE kamar_id = $1 ORDER BY dilepas DESC NULLS FIRST, barang.jenis, id DESC"
        )))
        .bind(kamar)
        .fetch_all(self.koneksi())
        .await
    }

    /// Kunci satu barang sampai transaksi selesai.
    pub async fn satu_barang(&mut self, id: Uuid) -> Result<Option<Barang>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{BARANG} WHERE id = $1 FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(self.koneksi())
        .await
    }

    pub async fn atur_barang(
        &mut self,
        id: Uuid,
        dipasang: Option<Date>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE barang SET dipasang = $2 WHERE id = $1")
            .bind(id)
            .bind(dipasang.map(ToSqlx::to_sqlx))
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    /// Barang lama dicatat dilepas, dan barang baru sejenis dipasang pada hari yang sama.
    pub async fn ganti_barang(
        &mut self,
        lama: &Barang,
        tanggal: Date,
    ) -> Result<Uuid, sqlx::Error> {
        sqlx::query("UPDATE barang SET dilepas = $2 WHERE id = $1")
            .bind(lama.id)
            .bind(tanggal.to_sqlx())
            .execute(self.koneksi())
            .await?;
        sqlx::query_scalar(
            "INSERT INTO barang (organisasi_id, kamar_id, jenis, dipasang)
             VALUES ($1, $2, $3::text::jenis_barang, $4) RETURNING id",
        )
        .bind(self.organisasi)
        .bind(lama.kamar_id)
        .bind(lama.jenis.0.teks())
        .bind(tanggal.to_sqlx())
        .fetch_one(self.koneksi())
        .await
    }

    /// Samakan barang terpasang dengan daftar di tipe kamarnya.
    ///
    /// Barang yang tidak ada di tipe dicatat dilepas, tidak dihapus. Bila tipenya
    /// dikembalikan pada hari yang sama, itu dianggap pembetulan dan barang
    /// semula dipasang lagi beserta tanggalnya.
    async fn samakan_barang(&mut self, kamar: &[Uuid], hari_ini: Date) -> Result<(), sqlx::Error> {
        for perintah in [
            "UPDATE barang b SET dilepas = greatest($2, b.dipasang)
             FROM kamar k JOIN tipe_kamar t ON t.id = k.tipe_id
             WHERE k.id = ANY($1) AND b.kamar_id = k.id AND b.dilepas IS NULL AND b.jenis <> ALL(t.barang)",
            "UPDATE barang b SET dilepas = NULL
             FROM kamar k JOIN tipe_kamar t ON t.id = k.tipe_id
             WHERE k.id = ANY($1) AND b.kamar_id = k.id AND b.dilepas >= $2 AND b.jenis = ANY(t.barang)
               AND NOT EXISTS (SELECT FROM barang a WHERE a.kamar_id = b.kamar_id AND a.jenis = b.jenis
                               AND (a.dilepas IS NULL OR a.id > b.id))",
            "INSERT INTO barang (organisasi_id, kamar_id, jenis)
             SELECT k.organisasi_id, k.id, j
             FROM kamar k JOIN tipe_kamar t ON t.id = k.tipe_id CROSS JOIN unnest(t.barang) AS j
             WHERE k.id = ANY($1) AND $2::date IS NOT NULL
               AND NOT EXISTS (SELECT FROM barang a WHERE a.kamar_id = k.id AND a.jenis = j AND a.dilepas IS NULL)",
        ] {
            sqlx::query(perintah)
                .bind(kamar)
                .bind(hari_ini.to_sqlx())
                .execute(self.koneksi())
                .await?;
        }
        Ok(())
    }
}
