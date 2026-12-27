//! Seluruh data sebuah kos untuk dibawa pergi pemiliknya.
//!
//! Berjalan di dalam [`Ruang`], jadi PostgreSQL yang menyaring organisasinya.

use sqlx::{Row, postgres::PgRow};

use crate::ruang::Ruang;

/// Satu file di dalam ekspor. Setiap kolomnya sudah berupa teks.
pub struct Tabel {
    pub nama: &'static str,
    pub judul: &'static [&'static str],
    sql: &'static str,
}

pub const TABEL: &[Tabel] = &[
    Tabel {
        nama: "kamar",
        judul: &[
            "Properti",
            "Kamar",
            "Lantai",
            "Tipe",
            "Lebar cm",
            "Panjang cm",
            "Harga per bulan",
            "Diarsipkan",
        ],
        sql: "SELECT r.nama, m.nomor, m.lantai::text, t.nama, t.lebar_cm::text, t.panjang_cm::text,
                     coalesce(m.harga_khusus, t.harga)::text, (m.diarsipkan_pada AT TIME ZONE 'Asia/Jakarta')::date::text
              FROM kamar m JOIN properti r ON r.id = m.properti_id JOIN tipe_kamar t ON t.id = m.tipe_id
              ORDER BY r.nama, m.lantai, m.nomor, m.id",
    },
    Tabel {
        nama: "barang",
        judul: &["Properti", "Kamar", "Barang", "Dipasang", "Dilepas"],
        sql: "SELECT r.nama, m.nomor, b.jenis::text, b.dipasang::text, b.dilepas::text
              FROM barang b JOIN kamar m ON m.id = b.kamar_id JOIN properti r ON r.id = m.properti_id
              ORDER BY r.nama, m.nomor, b.jenis, b.id",
    },
    Tabel {
        nama: "penghuni",
        judul: &["Nama", "Nomor HP", "Nama wali", "Nomor HP wali", "Persetujuan data"],
        sql: "SELECT nama, nomor_hp, wali_nama, wali_nomor_hp,
                     (persetujuan_pada AT TIME ZONE 'Asia/Jakarta')::date::text
              FROM penghuni ORDER BY nama, id",
    },
    Tabel {
        nama: "kontrak",
        judul: &[
            "Properti",
            "Kamar",
            "Penghuni",
            "Status",
            "Mulai",
            "Sampai",
            "Keluar",
            "Tanggal tagih",
            "Uang jaminan",
            "Harga per bulan",
            "Bayar setiap berapa bulan",
        ],
        sql: "SELECT r.nama, m.nomor, p.nama, k.status::text, k.mulai::text, k.sampai::text, k.berakhir::text,
                     k.tanggal_tagih::text, k.jaminan::text, t.harga::text, t.periode_bulan::text
              FROM kontrak k JOIN penghuni p ON p.id = k.penghuni_id
              JOIN kamar m ON m.id = k.kamar_id JOIN properti r ON r.id = m.properti_id
              LEFT JOIN LATERAL (SELECT harga, periode_bulan FROM ketentuan_kontrak
                                 WHERE kontrak_id = k.id ORDER BY berlaku DESC LIMIT 1) t ON true
              ORDER BY k.mulai, k.id",
    },
    Tabel {
        nama: "tagihan",
        judul: &[
            "Properti",
            "Kamar",
            "Penghuni",
            "Jenis",
            "Jatuh tempo",
            "Sampai sebelum",
            "Jumlah",
            "Denda per hari",
            "Denda paling banyak",
            "Denda dihapus",
            "Alasan batal",
        ],
        sql: "SELECT r.nama, m.nomor, p.nama, t.jenis::text, t.dari::text, t.sampai::text, t.jumlah::text,
                     t.denda_per_hari::text, t.denda_maks::text, CASE WHEN t.denda_dihapus THEN 'ya' END, t.alasan_batal
              FROM tagihan t JOIN kontrak k ON k.id = t.kontrak_id JOIN penghuni p ON p.id = k.penghuni_id
              JOIN kamar m ON m.id = k.kamar_id JOIN properti r ON r.id = m.properti_id
              ORDER BY t.dari, t.id",
    },
    Tabel {
        nama: "pembayaran",
        judul: &[
            "Tanggal",
            "Properti",
            "Kamar",
            "Penghuni",
            "Jumlah",
            "Cara",
            "Status",
            "Nomor kuitansi",
            "Alasan",
        ],
        sql: "SELECT y.tanggal::text, r.nama, m.nomor, p.nama, y.jumlah::text, y.metode::text, y.status::text,
                     y.nomor_kuitansi::text, y.alasan
              FROM pembayaran y JOIN kontrak k ON k.id = y.kontrak_id JOIN penghuni p ON p.id = k.penghuni_id
              JOIN kamar m ON m.id = k.kamar_id JOIN properti r ON r.id = m.properti_id
              ORDER BY y.tanggal, y.id",
    },
    Tabel {
        nama: "pengembalian",
        judul: &["Tanggal", "Properti", "Kamar", "Penghuni", "Jumlah", "Lewat", "Status", "Nomor kuitansi", "Alasan"],
        sql: "SELECT g.tanggal::text, r.nama, m.nomor, p.nama, g.jumlah::text, g.lewat, g.status,
                     y.nomor_kuitansi::text, g.alasan
              FROM pengembalian g JOIN pembayaran y ON y.id = g.pembayaran_id
              JOIN kontrak k ON k.id = y.kontrak_id JOIN penghuni p ON p.id = k.penghuni_id
              JOIN kamar m ON m.id = k.kamar_id JOIN properti r ON r.id = m.properti_id
              ORDER BY g.tanggal, g.id",
    },
    Tabel {
        nama: "pengeluaran",
        judul: &["Tanggal", "Properti", "Kamar", "Jenis", "Barang", "Jumlah", "Catatan", "Alasan batal"],
        sql: "SELECT x.tanggal::text, r.nama, m.nomor, x.kategori::text, b.jenis::text, x.jumlah::text,
                     x.catatan, x.alasan_batal
              FROM pengeluaran x JOIN properti r ON r.id = x.properti_id
              LEFT JOIN kamar m ON m.id = x.kamar_id LEFT JOIN barang b ON b.id = x.barang_id
              ORDER BY x.tanggal, x.id",
    },
    Tabel {
        nama: "keluhan",
        judul: &["Tanggal", "Properti", "Kamar", "Barang", "Isi", "Status", "Terakhir berubah"],
        sql: "SELECT (q.dibuat_pada AT TIME ZONE 'Asia/Jakarta')::date::text, r.nama, m.nomor,
                     b.jenis::text, q.isi, q.status::text, (q.berubah_pada AT TIME ZONE 'Asia/Jakarta')::date::text
              FROM keluhan q JOIN properti r ON r.id = q.properti_id
              LEFT JOIN kamar m ON m.id = q.kamar_id LEFT JOIN barang b ON b.id = q.barang_id
              ORDER BY q.id",
    },
    Tabel {
        nama: "pengumuman",
        judul: &["Tanggal", "Properti", "Judul", "Isi", "Ditarik"],
        sql: "SELECT (u.dibuat_pada AT TIME ZONE 'Asia/Jakarta')::date::text, r.nama, u.judul, u.isi,
                     (u.ditarik_pada AT TIME ZONE 'Asia/Jakarta')::date::text
              FROM pengumuman u JOIN properti r ON r.id = u.properti_id ORDER BY u.id",
    },
];

impl Ruang {
    pub async fn ekspor(&mut self, t: &Tabel) -> Result<Vec<Vec<Option<String>>>, sqlx::Error> {
        let baris: Vec<PgRow> = sqlx::query(t.sql).fetch_all(self.koneksi()).await?;
        baris
            .iter()
            .map(|b| (0..t.judul.len()).map(|i| b.try_get(i)).collect())
            .collect()
    }
}
