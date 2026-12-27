//! Tagihan, pembayaran, dan bukti transfernya.
//!
//! Semua perubahan di sini harus memegang kunci propertinya, sama seperti
//! perubahan kontrak. Indeks unik tetap menolak data ganda bila itu terlewat.

use std::collections::HashMap;

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use kos_domain::{
    kontrak::Status,
    tagihan::{Aturan, Bayar, Jadwal, Ketentuan, Tagihan as Hitung, hitung},
};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    kontrak::{Kontrak, Lingkup},
    kos::{Bangunan, Tanggal, ZonaDb, tidak_dikenal},
    ruang::Ruang,
};

#[derive(Debug, Clone, FromRow)]
pub struct Tagihan {
    pub id: Uuid,
    pub kontrak_id: Uuid,
    /// Kekurangan dari proses keluar, bukan sewa.
    pub keluar: bool,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub dari: Date,
    #[sqlx(try_from = "Tanggal")]
    pub sampai: Option<Date>,
    pub jumlah: i64,
    pub tenggang_hari: i16,
    pub denda_per_hari: i64,
    pub denda_maks: i64,
    pub denda_dihapus: bool,
    pub alasan_batal: Option<String>,
}

impl Tagihan {
    pub fn aturan(&self) -> Aturan {
        Aturan {
            tenggang_hari: self.tenggang_hari,
            denda_per_hari: self.denda_per_hari,
            denda_maks: self.denda_maks,
        }
    }

    pub fn hitungan(&self) -> Hitung {
        Hitung {
            jatuh_tempo: self.dari,
            jumlah: self.jumlah,
            aturan: self.aturan(),
            denda_dihapus: self.denda_dihapus,
            batal: self.alasan_batal.is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metode {
    Tunai,
    Transfer,
    /// Dipotong dari uang jaminan saat keluar.
    Jaminan,
    /// Lewat akun Midtrans milik owner. Dicatat sendiri setelah uangnya masuk.
    Online,
}

impl Metode {
    pub fn teks(self) -> &'static str {
        match self {
            Self::Tunai => "tunai",
            Self::Transfer => "transfer",
            Self::Jaminan => "jaminan",
            Self::Online => "online",
        }
    }
}

impl TryFrom<String> for Metode {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [Self::Tunai, Self::Transfer, Self::Jaminan, Self::Online]
            .into_iter()
            .find(|m| m.teks() == teks)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusPembayaran {
    Menunggu,
    Sah,
    Ditolak,
    Batal,
}

impl StatusPembayaran {
    pub fn teks(self) -> &'static str {
        match self {
            Self::Menunggu => "menunggu",
            Self::Sah => "sah",
            Self::Ditolak => "ditolak",
            Self::Batal => "batal",
        }
    }
}

impl TryFrom<String> for StatusPembayaran {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        [Self::Menunggu, Self::Sah, Self::Ditolak, Self::Batal]
            .into_iter()
            .find(|s| s.teks() == teks)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, FromRow)]
pub struct Pembayaran {
    pub id: Uuid,
    pub kontrak_id: Uuid,
    pub nama: String,
    pub properti_id: Uuid,
    pub nama_properti: String,
    /// Kamar yang ditempati pada tanggal pembayarannya.
    pub nomor: String,
    pub jumlah: i64,
    #[sqlx(try_from = "jiff_sqlx::Date")]
    pub tanggal: Date,
    #[sqlx(try_from = "String")]
    pub metode: Metode,
    #[sqlx(try_from = "String")]
    pub status: StatusPembayaran,
    pub berkas_id: Option<Uuid>,
    pub dicatat_oleh: Uuid,
    pub pencatat: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dicatat_pada: Timestamp,
    pub pemutus: Option<String>,
    pub alasan: Option<String>,
    pub nomor_kuitansi: Option<i64>,
    pub kunci: Uuid,
    /// Sudah atau sedang dikembalikan kepada penghuni.
    pub dikembalikan: i64,
    /// Misalnya "QRIS". Hanya untuk pembayaran online.
    pub cara: Option<String>,
    /// Midtrans bisa mengirim uangnya kembali ke pembayar.
    pub bisa_kembali: bool,
}

/// Isian pembayaran yang sudah diperiksa.
#[derive(Debug, Clone, Copy)]
pub struct IsiPembayaran {
    pub kunci: Uuid,
    pub jumlah: i64,
    pub tanggal: Date,
    pub metode: Metode,
    pub berkas: Option<Uuid>,
}

const TAGIHAN: &str = "SELECT t.id, t.kontrak_id, t.jenis = 'keluar' AS keluar, t.dari, t.sampai,
        t.jumlah, t.tenggang_hari, t.denda_per_hari, t.denda_maks, t.denda_dihapus, t.alasan_batal
    FROM tagihan t";

const PEMBAYARAN: &str =
    "SELECT b.id, b.kontrak_id, p.nama, m.properti_id, r.nama AS nama_properti,
        (SELECT n.nomor FROM ketentuan_kontrak t JOIN kamar n ON n.id = t.kamar_id
         WHERE t.kontrak_id = b.kontrak_id
         ORDER BY t.berlaku <= b.tanggal DESC, abs(t.berlaku - b.tanggal) LIMIT 1) AS nomor,
        b.jumlah, b.tanggal, b.metode::text AS metode, b.status::text AS status, b.berkas_id,
        b.dicatat_oleh, u.nama AS pencatat, b.dicatat_pada, v.nama AS pemutus, b.alasan,
        b.nomor_kuitansi, b.kunci,
        (SELECT coalesce(sum(g.jumlah), 0)::bigint FROM pengembalian g
         WHERE g.pembayaran_id = b.id AND g.status <> 'gagal') AS dikembalikan,
        o.cara, coalesce(o.bisa_kembali, false) AS bisa_kembali
    FROM pembayaran b
    LEFT JOIN transaksi_online o ON o.pembayaran_id = b.id
    JOIN kontrak k ON k.id = b.kontrak_id
    JOIN penghuni p ON p.id = k.penghuni_id
    JOIN kamar m ON m.id = k.kamar_id
    JOIN properti r ON r.id = m.properti_id
    JOIN pengguna u ON u.id = b.dicatat_oleh
    LEFT JOIN pengguna v ON v.id = b.diputus_oleh
    WHERE ($1::uuid IS NULL OR EXISTS (
              SELECT FROM penugasan t WHERE t.properti_id = m.properti_id AND t.keanggotaan_id = $1))
      AND ($2::uuid IS NULL OR p.keanggotaan_id = $2)";

/// Tagihan dan pembayaran yang sah, menurut ID kontraknya.
pub type Buku = HashMap<Uuid, (Vec<Tagihan>, Vec<Bayar>)>;

impl Ruang {
    // ── Membaca ─────────────────────────────────────────────────────────────

    /// Buku satu kontrak. Kosong bila belum ada tagihan maupun pembayaran.
    pub async fn buku(&mut self, kontrak: Uuid) -> Result<(Vec<Tagihan>, Vec<Bayar>), sqlx::Error> {
        let mut buku = self.isi_buku(Some(kontrak), None).await?;
        Ok(buku.remove(&kontrak).unwrap_or_default())
    }

    /// Buku semua kontrak, atau hanya di satu properti.
    pub async fn semua_buku(&mut self, properti: Option<Uuid>) -> Result<Buku, sqlx::Error> {
        self.isi_buku(None, properti).await
    }

    async fn isi_buku(
        &mut self,
        kontrak: Option<Uuid>,
        properti: Option<Uuid>,
    ) -> Result<Buku, sqlx::Error> {
        const SARING: &str = "($1::uuid IS NULL OR kontrak_id = $1)
            AND ($2::uuid IS NULL OR EXISTS (
                SELECT FROM kontrak k JOIN kamar m ON m.id = k.kamar_id
                WHERE k.id = kontrak_id AND m.properti_id = $2))";
        let mut buku = Buku::new();
        let tagihan: Vec<Tagihan> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{TAGIHAN} WHERE {SARING} ORDER BY t.dari, t.jenis"
        )))
        .bind(kontrak)
        .bind(properti)
        .fetch_all(self.koneksi())
        .await?;
        for t in tagihan {
            buku.entry(t.kontrak_id).or_default().0.push(t);
        }
        let bayar: Vec<(Uuid, jiff_sqlx::Date, i64)> =
            sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT kontrak_id, tanggal,
                        (jumlah - coalesce((SELECT sum(g.jumlah) FROM pengembalian g
                             WHERE g.pembayaran_id = pembayaran.id AND g.status <> 'gagal'), 0))::bigint
                 FROM pembayaran WHERE status = 'sah' AND {SARING} ORDER BY tanggal, id"
            )))
            .bind(kontrak)
            .bind(properti)
            .fetch_all(self.koneksi())
            .await?;
        for (kontrak, tanggal, jumlah) in bayar {
            buku.entry(kontrak).or_default().1.push(Bayar {
                tanggal: tanggal.to_jiff(),
                jumlah,
            });
        }
        Ok(buku)
    }

    pub async fn satu_tagihan(&mut self, id: Uuid) -> Result<Option<Tagihan>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{TAGIHAN} WHERE t.id = $1")))
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Pembayaran satu kontrak, yang terbaru lebih dulu.
    pub async fn pembayaran_kontrak(
        &mut self,
        kontrak: Uuid,
        lingkup: Lingkup,
    ) -> Result<Vec<Pembayaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PEMBAYARAN} AND b.kontrak_id = $3 ORDER BY b.tanggal DESC, b.id DESC"
        )))
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .bind(kontrak)
        .fetch_all(self.koneksi())
        .await
    }

    /// Semua yang menunggu keputusan, lalu 100 yang terakhir dicatat.
    pub async fn daftar_pembayaran(
        &mut self,
        lingkup: Lingkup,
    ) -> Result<Vec<Pembayaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT * FROM (
                 SELECT *, row_number() OVER (ORDER BY (status = 'menunggu') DESC, id DESC) AS urutan
                 FROM ({PEMBAYARAN}) isi
             ) semua
             WHERE status = 'menunggu' OR urutan <= 100 ORDER BY urutan"
        )))
        .bind(lingkup.tugas())
        .bind(lingkup.sendiri())
        .fetch_all(self.koneksi())
        .await
    }

    /// Uang yang sah dalam rentang tanggal itu, urut tanggal. `ke` tidak ikut.
    pub async fn pembayaran_sah(
        &mut self,
        dari: Date,
        ke: Date,
    ) -> Result<Vec<Pembayaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PEMBAYARAN} AND b.status = 'sah' AND b.tanggal >= $3 AND b.tanggal < $4
             ORDER BY b.tanggal, b.id"
        )))
        .bind(None::<Uuid>)
        .bind(None::<Uuid>)
        .bind(dari.to_sqlx())
        .bind(ke.to_sqlx())
        .fetch_all(self.koneksi())
        .await
    }

    /// Uang yang dikembalikan dalam rentang tanggal itu, beserta pembayarannya.
    pub async fn dikembalikan(
        &mut self,
        dari: Date,
        ke: Date,
    ) -> Result<Vec<(Pembayaran, Date, i64)>, sqlx::Error> {
        let kembali: Vec<(Uuid, jiff_sqlx::Date, i64)> = sqlx::query_as(
            "SELECT g.pembayaran_id, g.tanggal, g.jumlah FROM pengembalian g
             JOIN pembayaran b ON b.id = g.pembayaran_id AND b.status = 'sah'
             WHERE g.status <> 'gagal' AND g.tanggal >= $1 AND g.tanggal < $2 ORDER BY g.tanggal, g.id",
        )
        .bind(dari.to_sqlx())
        .bind(ke.to_sqlx())
        .fetch_all(self.koneksi())
        .await?;
        let mut hasil = Vec::with_capacity(kembali.len());
        for (id, tanggal, jumlah) in kembali {
            if let Some(p) = self.satu_pembayaran(id, Lingkup::Semua).await? {
                hasil.push((p, tanggal.to_jiff(), jumlah));
            }
        }
        Ok(hasil)
    }

    pub async fn satu_pembayaran(
        &mut self,
        id: Uuid,
        lingkup: Lingkup,
    ) -> Result<Option<Pembayaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PEMBAYARAN} AND b.id = $3")))
            .bind(lingkup.tugas())
            .bind(lingkup.sendiri())
            .bind(id)
            .fetch_optional(self.koneksi())
            .await
    }

    /// Pembayaran yang sudah tercatat dengan kunci ini.
    pub async fn pembayaran_berkunci(
        &mut self,
        kunci: Uuid,
    ) -> Result<Option<Pembayaran>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{PEMBAYARAN} AND b.kunci = $3"
        )))
        .bind(None::<Uuid>)
        .bind(None::<Uuid>)
        .bind(kunci)
        .fetch_optional(self.koneksi())
        .await
    }

    /// Jumlah uang jaminan yang dipakai membayar tagihan.
    pub async fn dari_jaminan(&mut self, kontrak: Uuid) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT coalesce(sum(jumlah), 0)::bigint FROM pembayaran
             WHERE kontrak_id = $1 AND metode = 'jaminan' AND status = 'sah'",
        )
        .bind(kontrak)
        .fetch_one(self.koneksi())
        .await
    }

    // ── Menerbitkan ─────────────────────────────────────────────────────────

    /// Tagihan sewa yang belum ada. Aman dipanggil berulang.
    pub async fn terbitkan(&mut self, kontrak: Uuid, hari_ini: Date) -> Result<u64, sqlx::Error> {
        self.terbitkan_dengan(kontrak, hari_ini, &[]).await
    }

    async fn terbitkan_dengan(
        &mut self,
        kontrak: Uuid,
        hari_ini: Date,
        lama: &[Tagihan],
    ) -> Result<u64, sqlx::Error> {
        let Some(k) = self
            .satu_kontrak(kontrak, Lingkup::Semua)
            .await?
            .filter(|k| k.status.0 == Status::Aktif)
        else {
            return Ok(0);
        };
        let Some(b) = self.bangunan(k.properti_id, None).await? else {
            return Ok(0);
        };
        let jadwal = self.jadwal(&k).await?;
        let sejak = match k.tagih_sejak {
            Some(t) => t,
            None => {
                let t = jadwal.awal_sejak(hari_ini);
                sqlx::query("UPDATE kontrak SET tagih_sejak = $2 WHERE id = $1")
                    .bind(kontrak)
                    .bind(t.to_sqlx())
                    .execute(self.koneksi())
                    .await?;
                t
            }
        };
        let (tagihan, bayar) = self.buku(kontrak).await?;
        let ada: Vec<(Date, Hitung)> = tagihan
            .iter()
            .filter_map(|t| Some((t.sampai?, t.hitungan())))
            .collect();
        let mut terbit = 0;
        for p in jadwal.kurang(sejak, b.aturan(), &ada, &bayar, hari_ini) {
            // Tagihan yang disusun ulang tetap memakai aturan denda semula.
            let lama = lama.iter().find(|t| t.dari == p.dari);
            let aturan = lama.map_or(b.aturan(), Tagihan::aturan);
            terbit += sqlx::query(
                "INSERT INTO tagihan (organisasi_id, kontrak_id, jenis, dari, sampai, jumlah,
                                      tenggang_hari, denda_per_hari, denda_maks, denda_dihapus)
                 VALUES ($1, $2, 'sewa', $3, $4, $5, $6, $7, $8, $9)
                 ON CONFLICT DO NOTHING",
            )
            .bind(self.organisasi)
            .bind(kontrak)
            .bind(p.dari.to_sqlx())
            .bind(p.sampai.to_sqlx())
            .bind(p.jumlah)
            .bind(aturan.tenggang_hari)
            .bind(aturan.denda_per_hari)
            .bind(aturan.denda_maks)
            .bind(lama.is_some_and(|t| t.denda_dihapus))
            .execute(self.koneksi())
            .await?
            .rows_affected();
        }
        Ok(terbit)
    }

    pub async fn jadwal(&mut self, k: &Kontrak) -> Result<Jadwal, sqlx::Error> {
        Ok(Jadwal {
            mulai: k.mulai,
            tanggal_tagih: k.tanggal_tagih,
            sampai: k.sampai,
            keluar: k.berakhir.or(k.rencana_keluar),
            ketentuan: self
                .ketentuan(k.id)
                .await?
                .iter()
                .map(|t| Ketentuan {
                    berlaku: t.berlaku,
                    harga: t.harga,
                    periode_bulan: t.periode_bulan,
                })
                .collect(),
        })
    }

    /// Setelah ketentuan berubah: tagihan sewa yang belum dibayar sama sekali
    /// dibuang bila terpilih, lalu diterbitkan lagi dengan ketentuan yang baru.
    pub async fn susun_ulang(
        &mut self,
        kontrak: Uuid,
        hari_ini: Date,
        terpilih: impl Fn(&Tagihan) -> bool,
    ) -> Result<(), sqlx::Error> {
        let lama = self.buang_tagihan(kontrak, hari_ini, terpilih).await?;
        self.terbitkan_dengan(kontrak, hari_ini, &lama).await?;
        Ok(())
    }

    /// Yang belum dibayar sama sekali dihapus. Hasilnya tagihan yang dihapus.
    async fn buang_tagihan(
        &mut self,
        kontrak: Uuid,
        hari_ini: Date,
        terpilih: impl Fn(&Tagihan) -> bool,
    ) -> Result<Vec<Tagihan>, sqlx::Error> {
        let (tagihan, bayar) = self.buku(kontrak).await?;
        let isi: Vec<Hitung> = tagihan.iter().map(Tagihan::hitungan).collect();
        let h = hitung(&isi, &bayar, hari_ini);
        let dibuang: Vec<Tagihan> = tagihan
            .into_iter()
            .zip(h.posisi)
            .filter(|(t, p)| {
                !t.keluar && t.alasan_batal.is_none() && p.terbayar == 0 && terpilih(t)
            })
            .map(|(t, _)| t)
            .collect();
        let id: Vec<Uuid> = dibuang.iter().map(|t| t.id).collect();
        sqlx::query("DELETE FROM tagihan WHERE id = ANY($1)")
            .bind(&id)
            .execute(self.koneksi())
            .await?;
        Ok(dibuang)
    }

    /// Tutup tagihan setelah hari terakhir tinggal, atau semuanya bila tanggalnya
    /// kosong. Yang sudah dibayar dibatalkan, sehingga uangnya menjadi kelebihan.
    pub async fn tutup_tagihan(
        &mut self,
        kontrak: Uuid,
        hari_ini: Date,
        setelah: Option<Date>,
        alasan: &str,
    ) -> Result<(), sqlx::Error> {
        self.buang_tagihan(kontrak, hari_ini, |t| setelah.is_none_or(|s| t.dari > s))
            .await?;
        sqlx::query(
            "UPDATE tagihan SET dibatalkan_pada = now(), alasan_batal = $3
             WHERE kontrak_id = $1 AND jenis = 'sewa' AND dibatalkan_pada IS NULL
               AND ($2::date IS NULL OR dari > $2)",
        )
        .bind(kontrak)
        .bind(setelah.map(ToSqlx::to_sqlx))
        .bind(alasan)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Kekurangan dari proses keluar, tanpa denda.
    pub async fn tagih_kekurangan(
        &mut self,
        kontrak: Uuid,
        tanggal: Date,
        jumlah: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO tagihan (organisasi_id, kontrak_id, jenis, dari, jumlah,
                                  tenggang_hari, denda_per_hari, denda_maks)
             VALUES ($1, $2, 'keluar', $3, $4, 0, 0, 0)",
        )
        .bind(self.organisasi)
        .bind(kontrak)
        .bind(tanggal.to_sqlx())
        .bind(jumlah)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn batalkan_tagihan(&mut self, id: Uuid, alasan: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE tagihan SET dibatalkan_pada = now(), alasan_batal = $2
             WHERE id = $1 AND dibatalkan_pada IS NULL",
        )
        .bind(id)
        .bind(alasan)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn hapus_denda(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE tagihan SET denda_dihapus = true WHERE id = $1")
            .bind(id)
            .execute(self.koneksi())
            .await?;
        Ok(())
    }

    pub async fn atur_tagihan_properti(
        &mut self,
        properti: Uuid,
        aturan: Aturan,
        cara_bayar: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE properti SET tenggang_hari = $2, denda_per_hari = $3, denda_maks = $4, cara_bayar = $5
             WHERE id = $1",
        )
        .bind(properti)
        .bind(aturan.tenggang_hari)
        .bind(aturan.denda_per_hari)
        .bind(aturan.denda_maks)
        .bind(cara_bayar)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    // ── Pembayaran ──────────────────────────────────────────────────────────

    /// Catat pembayaran. Yang langsung sah langsung mendapat nomor kuitansi.
    pub async fn catat_pembayaran(
        &mut self,
        kontrak: Uuid,
        isi: IsiPembayaran,
        sah: bool,
    ) -> Result<Uuid, sqlx::Error> {
        let nomor = if sah {
            Some(self.nomor_kuitansi().await?)
        } else {
            None
        };
        sqlx::query_scalar(
            "INSERT INTO pembayaran (organisasi_id, kontrak_id, kunci, jumlah, tanggal, metode, status,
                                     berkas_id, dicatat_oleh, diputus_oleh, diputus_pada, nomor_kuitansi)
             VALUES ($1, $2, $3, $4, $5, $6::text::metode_bayar,
                     CASE WHEN $7 THEN 'sah' ELSE 'menunggu' END::status_pembayaran,
                     $8, $9, CASE WHEN $7 THEN $9 END, CASE WHEN $7 THEN now() END, $10)
             RETURNING id",
        )
        .bind(self.organisasi)
        .bind(kontrak)
        .bind(isi.kunci)
        .bind(isi.jumlah)
        .bind(isi.tanggal.to_sqlx())
        .bind(isi.metode.teks())
        .bind(sah)
        .bind(isi.berkas)
        .bind(self.pelaku)
        .bind(nomor)
        .fetch_one(self.koneksi())
        .await
    }

    /// Barisnya terkunci sampai transaksi selesai, jadi nomornya tidak pernah ganda
    /// dan tidak ada yang terlewat bila transaksinya batal.
    async fn nomor_kuitansi(&mut self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "INSERT INTO urutan_kuitansi (organisasi_id, terakhir) VALUES ($1, 1)
             ON CONFLICT (organisasi_id) DO UPDATE SET terakhir = urutan_kuitansi.terakhir + 1
             RETURNING terakhir",
        )
        .bind(self.organisasi)
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn sahkan_pembayaran(&mut self, id: Uuid) -> Result<(), sqlx::Error> {
        let nomor = self.nomor_kuitansi().await?;
        sqlx::query(
            "UPDATE pembayaran SET status = 'sah', nomor_kuitansi = $2, diputus_oleh = $3, diputus_pada = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(nomor)
        .bind(self.pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Nomor kuitansi yang sudah terbit tetap menempel pada pembayaran yang batal.
    pub async fn tutup_pembayaran(
        &mut self,
        id: Uuid,
        status: StatusPembayaran,
        alasan: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE pembayaran SET status = $2::text::status_pembayaran, alasan = $3,
                    diputus_oleh = $4, diputus_pada = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(status.teks())
        .bind(alasan)
        .bind(self.pelaku)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    /// Kontrak yang sedang berjalan atau akan mulai di satu properti.
    pub async fn kontrak_aktif(&mut self, properti: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT k.id FROM kontrak k JOIN kamar m ON m.id = k.kamar_id
             WHERE m.properti_id = $1 AND k.status = 'aktif' ORDER BY k.id",
        )
        .bind(properti)
        .fetch_all(self.koneksi())
        .await
    }
}

impl Bangunan {
    pub fn aturan(&self) -> Aturan {
        Aturan {
            tenggang_hari: self.tenggang_hari,
            denda_per_hari: self.denda_per_hari,
            denda_maks: self.denda_maks,
        }
    }
}

// ── Pekerjaan harian, untuk semua pelanggan ─────────────────────────────────

/// Properti yang punya kontrak aktif, beserta organisasinya.
pub async fn properti_ditagih(pool: &PgPool) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT DISTINCT r.organisasi_id, r.id FROM properti r
         JOIN kamar m ON m.properti_id = r.id JOIN kontrak k ON k.kamar_id = m.id
         WHERE k.status = 'aktif' AND {} ORDER BY r.organisasi_id, r.id",
        crate::langganan::belum_terkunci("r.organisasi_id")
    )))
    .fetch_all(pool)
    .await
}

/// Terbitkan semua tagihan yang kurang di satu properti.
pub async fn terbitkan_properti(
    pool: &PgPool,
    organisasi: Uuid,
    properti: Uuid,
    kini: Timestamp,
) -> Result<u64, sqlx::Error> {
    // Tidak ada pelaku, karena tagihan otomatis tidak masuk riwayat.
    let mut ruang = Ruang::mulai(pool, organisasi, Uuid::nil()).await?;
    let Some(b) = ruang.kunci_bangunan(properti).await? else {
        return Ok(0);
    };
    let ZonaDb(zona) = b.zona_waktu;
    let hari_ini = zona.tanggal(kini);
    let mut terbit = 0;
    for kontrak in ruang.kontrak_aktif(properti).await? {
        terbit += ruang.terbitkan(kontrak, hari_ini).await?;
    }
    ruang.simpan().await?;
    Ok(terbit)
}
