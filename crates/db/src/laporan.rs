//! Data laporan yang tidak dibutuhkan halaman lain. Uangnya dibaca dengan query
//! yang sama seperti daftar pembayaran dan pengeluaran.

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use sqlx::FromRow;
use uuid::Uuid;

use crate::ruang::Ruang;

/// Kamar beserta kapan ia ada, termasuk yang sudah diarsipkan.
#[derive(Debug, FromRow)]
pub struct KamarTercatat {
    pub id: Uuid,
    pub properti_id: Uuid,
    pub nomor: String,
    pub lantai: i16,
    pub tipe: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    #[sqlx(try_from = "Waktu")]
    pub diarsipkan_pada: Option<Timestamp>,
}

#[derive(sqlx::Type)]
#[sqlx(transparent)]
struct Waktu(Option<jiff_sqlx::Timestamp>);

impl From<Waktu> for Option<Timestamp> {
    fn from(w: Waktu) -> Self {
        w.0.map(jiff_sqlx::Timestamp::to_jiff)
    }
}

/// Potongan kerusakan dari satu penghuni yang keluar.
#[derive(Debug, FromRow)]
pub struct PotonganKeluar {
    pub properti_id: Uuid,
    pub nama_properti: String,
    pub nomor: String,
    pub nama: String,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub berakhir: Date,
    pub jaminan: i64,
    /// Semua potongan, bisa lebih besar dari uang jaminannya.
    pub potongan: i64,
}

impl Ruang {
    /// Kamar di semua properti, urut lantai lalu nomor.
    pub async fn semua_kamar(&mut self) -> Result<Vec<KamarTercatat>, sqlx::Error> {
        sqlx::query_as(
            "SELECT k.id, k.properti_id, k.nomor, k.lantai, t.nama AS tipe, k.dibuat_pada, k.diarsipkan_pada
             FROM kamar k JOIN tipe_kamar t ON t.id = k.tipe_id
             ORDER BY k.lantai, length(k.nomor), k.nomor, k.id",
        )
        .fetch_all(self.koneksi())
        .await
    }

    /// Penghuni yang keluar dalam rentang itu dan dipotong jaminannya. `ke` tidak ikut.
    pub async fn potongan_keluar(
        &mut self,
        dari: Date,
        ke: Date,
    ) -> Result<Vec<PotonganKeluar>, sqlx::Error> {
        sqlx::query_as(
            "SELECT * FROM (
                 SELECT m.properti_id, r.nama AS nama_properti, m.nomor, p.nama, k.berakhir, k.jaminan,
                        ((SELECT coalesce(sum(biaya), 0) FROM pemeriksaan_barang b WHERE b.kontrak_id = k.id)
                         + (SELECT coalesce(sum(jumlah), 0) FROM potongan_jaminan j WHERE j.kontrak_id = k.id)
                        )::bigint AS potongan
                 FROM kontrak k
                 JOIN penghuni p ON p.id = k.penghuni_id
                 JOIN kamar m ON m.id = k.kamar_id
                 JOIN properti r ON r.id = m.properti_id
                 WHERE k.status = 'selesai' AND k.berakhir >= $1 AND k.berakhir < $2
             ) semua
             WHERE potongan > 0 ORDER BY berakhir, nomor",
        )
        .bind(dari.to_sqlx())
        .bind(ke.to_sqlx())
        .fetch_all(self.koneksi())
        .await
    }
}
