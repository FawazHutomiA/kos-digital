//! Menutup usaha kos: dijadwalkan owner, bisa dibatalkan, lalu semua datanya
//! dihapus oleh pekerjaan harian.

use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    berkas::letak_berkas,
    notifikasi::{Jenis, Kabar, kabari_owner},
    ruang::Ruang,
};

/// Waktu untuk berubah pikiran dan mengunduh data.
pub const TUNGGU_HARI: i32 = 30;

/// Semua tabel milik sebuah kos, dari yang menunjuk ke yang ditunjuk. Tabel baru
/// wajib ditambahkan di sini atau di [`DISIMPAN`], dan ujinya mengingatkan.
pub const DIHAPUS: &[&str] = &[
    "akses_bantuan",
    "izin_bantuan",
    "notifikasi",
    "pengumuman",
    "pemakaian",
    "pemakaian_ai",
    "pengaturan_ai",
    "pengeluaran",
    "keluhan_foto",
    "keluhan_log",
    "keluhan",
    "harga_barang",
    "pengembalian",
    "transaksi_online",
    "akun_midtrans",
    "pembayaran",
    "berkas",
    "tagihan",
    "urutan_kuitansi",
    "pemeriksaan_barang",
    "potongan_jaminan",
    "ketentuan_kontrak",
    "undangan_properti",
    "undangan",
    "kontrak",
    "penghuni",
    "penugasan",
    "barang",
    "kamar",
    "tipe_kamar",
    "properti",
    "tautan_sandi",
    "keanggotaan",
    "log_audit",
];

/// Pembukuan Tom Kos sendiri. Tidak berisi data penghuni.
pub const DISIMPAN: &[&str] = &["langganan", "faktur", "log_platform"];

impl Ruang {
    /// Hari penghapusannya, atau kosong untuk membatalkan. Salah bila tidak ada
    /// yang berubah.
    pub async fn atur_penutupan(&mut self, tanggal: Option<Date>) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE organisasi SET hapus_pada = $2
             WHERE id = $1 AND (hapus_pada IS NULL) = ($2::date IS NOT NULL)",
        )
        .bind(self.organisasi)
        .bind(tanggal.map(ToSqlx::to_sqlx))
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected() == 1)
    }
}

/// Ingatkan owner tiga hari sebelumnya. Aman dipanggil setiap hari.
pub async fn ingatkan(pool: &PgPool, hari_ini: Date) -> Result<(), sqlx::Error> {
    let dekat: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, hapus_pada::text FROM organisasi
         WHERE hapus_pada <= $1::date + 3 AND hapus_pada > $1 AND dihapus_pada IS NULL",
    )
    .bind(hari_ini.to_sqlx())
    .fetch_all(pool)
    .await?;
    for (organisasi, tanggal) in dekat {
        let kabar = Kabar {
            jenis: Jenis::DataPribadi,
            judul: "Kos Anda segera dihapus".into(),
            isi: "Unduh datanya sekarang, atau batalkan penutupannya di halaman Langganan.".into(),
            tujuan: "/langganan".into(),
            kunci: Some(format!("tutup:{tanggal}")),
            pengumuman: None,
        };
        kabari_owner(pool, organisasi, &kabar).await?;
    }
    Ok(())
}

/// Kos yang harus dihapus hari ini, termasuk yang terlewat.
pub async fn jatuh_tempo(pool: &PgPool, hari_ini: Date) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM organisasi WHERE hapus_pada <= $1 AND dihapus_pada IS NULL ORDER BY id",
    )
    .bind(hari_ini.to_sqlx())
    .fetch_all(pool)
    .await
}

/// Penghapusan yang belum disimpan. Berkasnya dihapus dulu, baru
/// [`Penghapusan::selesai`]. Bila berkasnya gagal dihapus, catatannya masih ada
/// dan besok dicoba lagi.
pub struct Penghapusan {
    tx: Transaction<'static, Postgres>,
    pub berkas: Vec<String>,
}

impl Penghapusan {
    pub async fn selesai(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await
    }
}

/// Kosong bila penutupannya sudah dibatalkan atau sudah selesai.
pub async fn hapus(
    pool: &PgPool,
    organisasi: Uuid,
    hari_ini: Date,
) -> Result<Option<Penghapusan>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let jadi: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM organisasi WHERE id = $1 AND hapus_pada <= $2 AND dihapus_pada IS NULL FOR UPDATE",
    )
    .bind(organisasi)
    .bind(hari_ini.to_sqlx())
    .fetch_optional(&mut *tx)
    .await?;
    if jadi.is_none() {
        return Ok(None);
    }
    let berkas: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM berkas WHERE organisasi_id = $1")
        .bind(organisasi)
        .fetch_all(&mut *tx)
        .await?;
    for tabel in DIHAPUS {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {tabel} WHERE organisasi_id = $1"
        )))
        .bind(organisasi)
        .execute(&mut *tx)
        .await?;
    }
    for perintah in [
        "UPDATE faktur SET status = 'batal' WHERE organisasi_id = $1 AND status IN ('menunggu', 'diperiksa')",
        "UPDATE faktur SET pengirim = NULL WHERE organisasi_id = $1",
        "UPDATE langganan SET paket = 'gratis', coba = false, sampai = NULL WHERE organisasi_id = $1",
        "UPDATE organisasi SET nama = 'Kos dihapus', dihapus_pada = now() WHERE id = $1",
    ] {
        sqlx::query(perintah)
            .bind(organisasi)
            .execute(&mut *tx)
            .await?;
    }
    Ok(Some(Penghapusan {
        tx,
        berkas: berkas
            .into_iter()
            .map(|id| letak_berkas(organisasi, id))
            .collect(),
    }))
}
