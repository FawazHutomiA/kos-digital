//! Paket setiap kos, tagihan langganannya, admin platform, dan akses bantuan.
//!
//! Fungsi di luar [`Ruang`] berjalan sebagai pemilik tabel. Di dalam ruang
//! pelanggan, PostgreSQL hanya mengizinkan paketnya dibaca.

use jiff::{Timestamp, civil::Date};
use jiff_sqlx::ToSqlx;
use kos_domain::{
    akun::Identitas,
    langganan::{Keadaan, Langganan, Paket, TENGGANG_HARI, sisa_nilai},
};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    kos::{Tanggal, tidak_dikenal},
    notifikasi::{Jenis, Kabar, Penerima},
    ruang::Ruang,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaketDb(pub Paket);

impl TryFrom<String> for PaketDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        Paket::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| tidak_dikenal(&teks))
    }
}

#[derive(Debug, Clone, Copy, FromRow)]
pub struct LanggananDb {
    #[sqlx(try_from = "String")]
    pub paket: PaketDb,
    pub coba: bool,
    #[sqlx(try_from = "Tanggal")]
    pub sampai: Option<Date>,
}

impl From<LanggananDb> for Langganan {
    fn from(l: LanggananDb) -> Self {
        Self {
            paket: l.paket.0,
            coba: l.coba,
            sampai: l.sampai,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFaktur {
    /// Belum dibayar.
    Menunggu,
    /// Owner sudah mentransfer, admin belum memeriksanya.
    Diperiksa,
    Lunas,
    Batal,
}

impl TryFrom<String> for StatusFaktur {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        match teks.as_str() {
            "menunggu" => Ok(Self::Menunggu),
            "diperiksa" => Ok(Self::Diperiksa),
            "lunas" => Ok(Self::Lunas),
            "batal" => Ok(Self::Batal),
            _ => Err(tidak_dikenal(&teks)),
        }
    }
}

/// Satu tagihan langganan.
#[derive(Debug, Clone, FromRow)]
pub struct Faktur {
    pub id: Uuid,
    pub organisasi_id: Uuid,
    pub organisasi: String,
    pub nomor: i64,
    #[sqlx(try_from = "String")]
    pub paket: PaketDb,
    pub bulan: i16,
    pub kamar: i32,
    pub harga: i64,
    pub potongan: i64,
    #[sqlx(try_from = "String")]
    pub status: StatusFaktur,
    pub pengirim: Option<String>,
    pub catatan: Option<String>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    #[sqlx(try_from = "Tanggal")]
    pub dari: Option<Date>,
    #[sqlx(try_from = "Tanggal")]
    pub sampai: Option<Date>,
}

const FAKTUR: &str =
    "SELECT f.id, f.organisasi_id, o.nama AS organisasi, f.nomor, f.paket::text AS paket,
        f.bulan, f.kamar, f.harga, f.potongan, f.status::text AS status, f.pengirim, f.catatan,
        f.dibuat_pada, f.dari, f.sampai
 FROM faktur f JOIN organisasi o ON o.id = f.organisasi_id";

/// Yang dihitung terhadap batas paket.
#[derive(Debug, Clone, Copy, FromRow)]
pub struct Isi {
    /// Kamar yang tidak diarsipkan di semua properti.
    pub kamar: i64,
    /// Penjaga yang aktif, tanpa undangan yang belum dipakai.
    pub penjaga: i64,
}

const ISI: &str = "SELECT
    (SELECT count(*) FROM kamar WHERE organisasi_id = $1 AND diarsipkan_pada IS NULL) AS kamar,
    (SELECT count(*) FROM keanggotaan
     WHERE organisasi_id = $1 AND peran = 'penjaga' AND dicabut_pada IS NULL) AS penjaga";

#[derive(Debug, FromRow)]
pub struct Izin {
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub sampai: Timestamp,
}

#[derive(Debug, FromRow)]
pub struct Akses {
    pub id: Uuid,
    pub admin: String,
    pub rute: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub waktu: Timestamp,
}

/// Penambahan kamar dan penjaga di satu kos menjadi bergiliran, supaya dua
/// permintaan bersamaan tidak melewati batas paketnya.
pub(crate) async fn antre(db: &mut PgConnection, organisasi: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('paket' || $1::text, 0))")
        .bind(organisasi)
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn isi(db: &mut PgConnection, organisasi: Uuid) -> Result<Isi, sqlx::Error> {
    sqlx::query_as(ISI).bind(organisasi).fetch_one(db).await
}

impl Ruang {
    pub async fn antre_paket(&mut self) -> Result<(), sqlx::Error> {
        let organisasi = self.organisasi;
        antre(self.koneksi(), organisasi).await
    }

    pub async fn isi_paket(&mut self) -> Result<Isi, sqlx::Error> {
        let organisasi = self.organisasi;
        isi(self.koneksi(), organisasi).await
    }

    /// Apakah kamar sebanyak ini masih boleh ditambahkan. Penambahan lain di kos
    /// yang sama menunggu sampai transaksi ini selesai.
    pub async fn muat_kamar(&mut self, paket: Paket, tambah: usize) -> Result<bool, sqlx::Error> {
        let Some(batas) = paket.batas_kamar() else {
            return Ok(true);
        };
        self.antre_paket().await?;
        let ada = self.isi_paket().await?.kamar;
        Ok(tambah == 0 || ada + i64::try_from(tambah).unwrap_or(i64::MAX - ada) <= batas)
    }

    /// Undangan penjaga yang masih bisa dipakai.
    pub async fn undangan_penjaga(&mut self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM undangan WHERE peran = 'penjaga'
               AND dipakai_pada IS NULL AND dibatalkan_pada IS NULL AND kedaluwarsa > now()",
        )
        .fetch_one(self.koneksi())
        .await
    }

    pub async fn daftar_faktur(&mut self) -> Result<Vec<Faktur>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{FAKTUR} ORDER BY f.id DESC LIMIT 50"
        )))
        .fetch_all(self.koneksi())
        .await
    }

    // ── Akses bantuan ───────────────────────────────────────────────────────

    pub async fn izin_bantuan(&mut self) -> Result<Option<Izin>, sqlx::Error> {
        sqlx::query_as(
            "SELECT dibuat_pada, sampai FROM izin_bantuan
             WHERE dicabut_pada IS NULL AND sampai > now() ORDER BY id DESC LIMIT 1",
        )
        .fetch_optional(self.koneksi())
        .await
    }

    /// Izin yang lama berhenti saat izin baru diberikan.
    pub async fn beri_izin(&mut self, jam: i32) -> Result<(), sqlx::Error> {
        self.cabut_izin().await?;
        let (organisasi, pelaku) = (self.organisasi, self.pelaku);
        sqlx::query(
            "INSERT INTO izin_bantuan (organisasi_id, diberikan_oleh, sampai)
             VALUES ($1, $2, now() + make_interval(hours => $3))",
        )
        .bind(organisasi)
        .bind(pelaku)
        .bind(jam)
        .execute(self.koneksi())
        .await?;
        Ok(())
    }

    pub async fn cabut_izin(&mut self) -> Result<bool, sqlx::Error> {
        let hasil = sqlx::query(
            "UPDATE izin_bantuan SET dicabut_pada = now() WHERE dicabut_pada IS NULL AND sampai > now()",
        )
        .execute(self.koneksi())
        .await?;
        Ok(hasil.rows_affected() > 0)
    }

    pub async fn daftar_akses(&mut self) -> Result<Vec<Akses>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, admin, rute, waktu FROM akses_bantuan ORDER BY id DESC LIMIT 100",
        )
        .fetch_all(self.koneksi())
        .await
    }
}

// ── Tindakan owner ──────────────────────────────────────────────────────────

pub(crate) async fn kunci(
    db: &mut PgConnection,
    organisasi: Uuid,
) -> Result<Langganan, sqlx::Error> {
    let l: LanggananDb = sqlx::query_as(
        "SELECT paket::text AS paket, coba, sampai FROM langganan WHERE organisasi_id = $1 FOR UPDATE",
    )
    .bind(organisasi)
    .fetch_one(db)
    .await?;
    Ok(l.into())
}

async fn catat(
    db: &mut PgConnection,
    organisasi: Uuid,
    pelaku: Uuid,
    aksi: &str,
    sasaran: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO log_audit (organisasi_id, pelaku_id, aksi, sasaran) VALUES ($1, $2, $3, $4)",
    )
    .bind(organisasi)
    .bind(pelaku)
    .bind(aksi)
    .bind(sasaran)
    .execute(db)
    .await?;
    Ok(())
}

/// Salah bila kamar atau penjaganya melebihi batas paket Gratis, atau paket
/// yang dibayar masih berjalan.
pub async fn pilih_gratis(
    pool: &PgPool,
    organisasi: Uuid,
    pelaku: Uuid,
    hari_ini: Date,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    antre(&mut tx, organisasi).await?;
    let l = kunci(&mut tx, organisasi).await?;
    let i = isi(&mut tx, organisasi).await?;
    if l.paket == Paket::Gratis {
        return Ok(true);
    }
    if !l.boleh_pilih(Paket::Gratis, hari_ini) || !Paket::Gratis.muat(i.kamar, i.penjaga) {
        return Ok(false);
    }
    jadikan_gratis(&mut tx, organisasi).await?;
    catat(&mut tx, organisasi, pelaku, "paket_dipilih", "Gratis").await?;
    tx.commit().await?;
    Ok(true)
}

pub(crate) async fn jadikan_gratis(
    db: &mut PgConnection,
    organisasi: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE langganan SET paket = 'gratis', coba = false, sampai = NULL WHERE organisasi_id = $1",
    )
    .bind(organisasi)
    .execute(db)
    .await?;
    Ok(())
}

/// Nilai paket lama yang belum terpakai, bila paket baru ini lebih tinggi.
async fn potongan(
    db: &mut PgConnection,
    organisasi: Uuid,
    l: &Langganan,
    paket: Paket,
    hari_ini: Date,
) -> Result<i64, sqlx::Error> {
    if l.coba || paket <= l.paket {
        return Ok(0);
    }
    let lunas: Vec<(i64, jiff_sqlx::Date, jiff_sqlx::Date)> = sqlx::query_as(
        "SELECT harga, dari, sampai FROM faktur
         WHERE organisasi_id = $1 AND status = 'lunas' AND sampai >= $2 AND sampai >= dari",
    )
    .bind(organisasi)
    .bind(hari_ini.to_sqlx())
    .fetch_all(db)
    .await?;
    Ok(lunas
        .into_iter()
        .map(|(harga, dari, sampai)| sisa_nilai(harga, dari.to_jiff(), sampai.to_jiff(), hari_ini))
        .sum())
}

#[derive(Debug, PartialEq, Eq)]
pub enum HasilFaktur {
    Dibuat,
    /// Pembayaran sebelumnya belum selesai diperiksa admin.
    MasihDiperiksa,
    /// Paket yang lebih mahal masih berjalan.
    BelumBoleh,
    /// Penjaganya lebih banyak dari batas paket ini.
    TidakMuat,
    /// Sisa paket lama lebih besar dari harga yang baru, jadi sebagian akan hangus.
    TerlaluPendek,
}

/// Harganya dihitung dari jumlah kamar saat ini.
pub async fn buat_faktur(
    pool: &PgPool,
    organisasi: Uuid,
    pelaku: Uuid,
    paket: Paket,
    bulan: i16,
    hari_ini: Date,
) -> Result<HasilFaktur, sqlx::Error> {
    let mut tx = pool.begin().await?;
    antre(&mut tx, organisasi).await?;
    let l = kunci(&mut tx, organisasi).await?;
    if !l.boleh_pilih(paket, hari_ini) {
        return Ok(HasilFaktur::BelumBoleh);
    }
    let i = isi(&mut tx, organisasi).await?;
    if !paket.muat(i.kamar, i.penjaga) {
        return Ok(HasilFaktur::TidakMuat);
    }
    let harga = paket.harga(i.kamar, bulan);
    let potongan = potongan(&mut tx, organisasi, &l, paket, hari_ini).await?;
    if potongan >= harga {
        return Ok(HasilFaktur::TerlaluPendek);
    }
    sqlx::query(
        "UPDATE faktur SET status = 'batal' WHERE organisasi_id = $1 AND status = 'menunggu'",
    )
    .bind(organisasi)
    .execute(&mut *tx)
    .await?;
    let hasil = sqlx::query(
        "INSERT INTO faktur (organisasi_id, paket, bulan, kamar, harga, potongan, dibuat_oleh)
         VALUES ($1, $2::text::paket, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(organisasi)
    .bind(paket.teks())
    .bind(bulan)
    .bind(i32::try_from(i.kamar).unwrap_or(i32::MAX))
    .bind(harga)
    .bind(potongan)
    .bind(pelaku)
    .execute(&mut *tx)
    .await?;
    if hasil.rows_affected() == 0 {
        return Ok(HasilFaktur::MasihDiperiksa);
    }
    let sasaran = format!("{} untuk {bulan} bulan", paket.nama());
    catat(&mut tx, organisasi, pelaku, "langganan_ditagih", &sasaran).await?;
    tx.commit().await?;
    Ok(HasilFaktur::Dibuat)
}

/// Salah bila tagihannya tidak ada atau tidak sedang menunggu pembayaran.
pub async fn bayar_faktur(
    pool: &PgPool,
    organisasi: Uuid,
    pelaku: Uuid,
    id: Uuid,
    pengirim: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let hasil = sqlx::query(
        "UPDATE faktur SET status = 'diperiksa', pengirim = $3, catatan = NULL
         WHERE id = $1 AND organisasi_id = $2 AND status = 'menunggu'",
    )
    .bind(id)
    .bind(organisasi)
    .bind(pengirim)
    .execute(&mut *tx)
    .await?;
    if hasil.rows_affected() == 0 {
        return Ok(false);
    }
    catat(&mut tx, organisasi, pelaku, "langganan_dibayar", "").await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn batalkan_faktur(
    pool: &PgPool,
    organisasi: Uuid,
    pelaku: Uuid,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let hasil = sqlx::query(
        "UPDATE faktur SET status = 'batal' WHERE id = $1 AND organisasi_id = $2 AND status = 'menunggu'",
    )
    .bind(id)
    .bind(organisasi)
    .execute(&mut *tx)
    .await?;
    if hasil.rows_affected() == 0 {
        return Ok(false);
    }
    catat(&mut tx, organisasi, pelaku, "langganan_dibatalkan", "").await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn cara_bayar(pool: &PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT cara_bayar FROM pengaturan_platform")
        .fetch_one(pool)
        .await
}

// ── Admin platform ──────────────────────────────────────────────────────────

pub async fn admin(pool: &PgPool, pengguna: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM admin_platform WHERE pengguna_id = $1)")
        .bind(pengguna)
        .fetch_one(pool)
        .await
}

/// Salah bila akunnya tidak ada. Hanya bisa dari perintah, tidak pernah lewat API.
pub async fn atur_admin(
    pool: &PgPool,
    identitas: &Identitas,
    aktif: bool,
) -> Result<bool, sqlx::Error> {
    let pengguna: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM pengguna WHERE email = $1 OR nomor_hp = $2")
            .bind(identitas.email())
            .bind(identitas.nomor_hp())
            .fetch_optional(pool)
            .await?;
    let Some(pengguna) = pengguna else {
        return Ok(false);
    };
    let perintah = if aktif {
        "INSERT INTO admin_platform (pengguna_id) VALUES ($1) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM admin_platform WHERE pengguna_id = $1"
    };
    sqlx::query(perintah).bind(pengguna).execute(pool).await?;
    Ok(true)
}

async fn catat_platform(
    db: &mut PgConnection,
    admin: Uuid,
    organisasi: Option<Uuid>,
    aksi: &str,
    sasaran: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO log_platform (admin_id, organisasi_id, aksi, sasaran) VALUES ($1, $2, $3, $4)",
    )
    .bind(admin)
    .bind(organisasi)
    .bind(aksi)
    .bind(sasaran)
    .execute(db)
    .await?;
    Ok(())
}

/// Satu pelanggan. Hanya jumlah dan kontak owner, tanpa data penghuninya.
#[derive(Debug, FromRow)]
pub struct Pelanggan {
    pub id: Uuid,
    pub nama: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    pub owner: Vec<String>,
    #[sqlx(flatten)]
    pub langganan: LanggananDb,
    #[sqlx(flatten)]
    pub isi: Isi,
    /// Jumlah kamar pada pembayaran terakhir.
    pub kamar_dibayar: Option<i32>,
    pub ai_sebulan: i64,
    /// Akses bantuan yang sedang diizinkan owner.
    pub bantuan: bool,
}

pub async fn pelanggan(pool: &PgPool) -> Result<Vec<Pelanggan>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.id, o.nama, o.dibuat_pada, l.paket::text AS paket, l.coba, l.sampai,
                ARRAY(SELECT concat_ws(', ', p.nama, p.email, p.nomor_hp)
                      FROM keanggotaan k JOIN pengguna p ON p.id = k.pengguna_id
                      WHERE k.organisasi_id = o.id AND k.peran = 'owner' AND k.dicabut_pada IS NULL
                      ORDER BY k.id) AS owner,
                (SELECT count(*) FROM kamar m
                 WHERE m.organisasi_id = o.id AND m.diarsipkan_pada IS NULL) AS kamar,
                (SELECT count(*) FROM keanggotaan k
                 WHERE k.organisasi_id = o.id AND k.peran = 'penjaga' AND k.dicabut_pada IS NULL) AS penjaga,
                (SELECT f.kamar FROM faktur f WHERE f.organisasi_id = o.id AND f.status = 'lunas'
                 ORDER BY f.lunas_pada DESC LIMIT 1) AS kamar_dibayar,
                (SELECT count(*) FROM pemakaian_ai a WHERE a.organisasi_id = o.id AND a.hasil <> 'gagal'
                   AND a.dibuat_pada >= date_trunc('month', now() AT TIME ZONE 'Asia/Jakarta')
                                        AT TIME ZONE 'Asia/Jakarta') AS ai_sebulan,
                EXISTS (SELECT FROM izin_bantuan z WHERE z.organisasi_id = o.id
                          AND z.dicabut_pada IS NULL AND z.sampai > now()) AS bantuan
         FROM organisasi o JOIN langganan l ON l.organisasi_id = o.id
         ORDER BY o.id DESC",
    )
    .fetch_all(pool)
    .await
}

/// Yang menunggu diperiksa lebih dulu, lalu yang terbaru.
pub async fn semua_faktur(pool: &PgPool) -> Result<Vec<Faktur>, sqlx::Error> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{FAKTUR} WHERE f.status <> 'batal' ORDER BY f.status = 'diperiksa' DESC, f.id DESC LIMIT 100"
    )))
    .fetch_all(pool)
    .await
}

/// Terima pembayaran dan jalankan paketnya. Kosong bila tagihannya sudah
/// selesai atau tidak ada, sehingga aman ditekan dua kali.
pub async fn sahkan_faktur(
    pool: &PgPool,
    admin: Uuid,
    id: Uuid,
    hari_ini: Date,
) -> Result<Option<(Uuid, Paket, Date)>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let faktur: Option<(Uuid, i64, String, i16)> = sqlx::query_as(
        "SELECT organisasi_id, nomor, paket::text, bulan FROM faktur
         WHERE id = $1 AND status IN ('menunggu', 'diperiksa') FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((organisasi, nomor, paket, bulan)) = faktur else {
        return Ok(None);
    };
    let PaketDb(paket) = paket.try_into()?;
    let l = kunci(&mut tx, organisasi).await?;
    let (dari, sampai) = l.masa_baru(paket, bulan, hari_ini);
    if !l.coba && paket > l.paket {
        // Sisanya sudah menjadi potongan, jadi tidak boleh terhitung lagi.
        sqlx::query(
            "UPDATE faktur SET sampai = $2::date - 1
             WHERE organisasi_id = $1 AND status = 'lunas' AND sampai >= $2",
        )
        .bind(organisasi)
        .bind(hari_ini.to_sqlx())
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE faktur SET status = 'lunas', lunas_pada = now(), dari = $2, sampai = $3, catatan = NULL
         WHERE id = $1",
    )
    .bind(id)
    .bind(dari.to_sqlx())
    .bind(sampai.to_sqlx())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE langganan SET paket = $2::text::paket, coba = false, sampai = $3 WHERE organisasi_id = $1",
    )
    .bind(organisasi)
    .bind(paket.teks())
    .bind(sampai.to_sqlx())
    .execute(&mut *tx)
    .await?;
    let sasaran = format!("tagihan nomor {nomor}");
    catat_platform(
        &mut tx,
        admin,
        Some(organisasi),
        "faktur_disahkan",
        &sasaran,
    )
    .await?;
    tx.commit().await?;
    Ok(Some((organisasi, paket, sampai)))
}

/// Transfernya tidak ditemukan. Owner bisa memperbaiki dan mengirim lagi.
pub async fn tolak_faktur(
    pool: &PgPool,
    admin: Uuid,
    id: Uuid,
    alasan: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let faktur: Option<(Uuid, i64)> = sqlx::query_as(
        "UPDATE faktur SET status = 'menunggu', catatan = $2 WHERE id = $1 AND status = 'diperiksa'
         RETURNING organisasi_id, nomor",
    )
    .bind(id)
    .bind(alasan)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((organisasi, nomor)) = faktur else {
        return Ok(None);
    };
    let sasaran = format!("tagihan nomor {nomor}: {alasan}");
    catat_platform(&mut tx, admin, Some(organisasi), "faktur_ditolak", &sasaran).await?;
    tx.commit().await?;
    Ok(Some(organisasi))
}

/// Tambah masa berlaku tanpa tagihan. Kosong bila kosnya tidak ada atau
/// memakai paket Gratis, yang tidak punya masa berlaku.
pub async fn perpanjang(
    pool: &PgPool,
    admin: Uuid,
    organisasi: Uuid,
    hari: i32,
    alasan: &str,
    hari_ini: Date,
) -> Result<Option<Date>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let sampai: Option<jiff_sqlx::Date> = sqlx::query_scalar(
        "UPDATE langganan SET sampai = greatest(sampai, $2) + $3
         WHERE organisasi_id = $1 AND sampai IS NOT NULL RETURNING sampai",
    )
    .bind(organisasi)
    .bind(hari_ini.to_sqlx())
    .bind(hari)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(sampai) = sampai else {
        return Ok(None);
    };
    let sasaran = format!("{hari} hari: {alasan}");
    catat_platform(&mut tx, admin, Some(organisasi), "masa_ditambah", &sasaran).await?;
    tx.commit().await?;
    Ok(Some(sampai.to_jiff()))
}

pub async fn atur_cara_bayar(pool: &PgPool, admin: Uuid, isi: &str) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE pengaturan_platform SET cara_bayar = $1")
        .bind(isi)
        .execute(&mut *tx)
        .await?;
    catat_platform(&mut tx, admin, None, "cara_bayar_diatur", isi).await?;
    tx.commit().await?;
    Ok(())
}

// ── Akses bantuan ───────────────────────────────────────────────────────────

/// Catat satu permintaan admin, bila owner sedang mengizinkannya. Tanpa izin
/// tidak ada yang tercatat dan hasilnya kosong.
pub async fn pakai_izin(
    pool: &PgPool,
    organisasi: Uuid,
    admin: Uuid,
    rute: &str,
    jalur: &str,
) -> Result<Option<LanggananDb>, sqlx::Error> {
    sqlx::query_as(
        "WITH izin AS (
             SELECT z.id, p.nama FROM izin_bantuan z
             JOIN admin_platform a ON a.pengguna_id = $2 JOIN pengguna p ON p.id = $2
             WHERE z.organisasi_id = $1 AND z.dicabut_pada IS NULL AND z.sampai > now()
             ORDER BY z.id DESC LIMIT 1
         ), catat AS (
             INSERT INTO akses_bantuan (organisasi_id, izin_id, admin_id, admin, rute, jalur)
             SELECT $1, id, $2, nama, $3, $4 FROM izin RETURNING organisasi_id
         )
         SELECT l.paket::text AS paket, l.coba, l.sampai
         FROM catat c JOIN langganan l ON l.organisasi_id = c.organisasi_id",
    )
    .bind(organisasi)
    .bind(admin)
    .bind(rute)
    .bind(jalur)
    .fetch_optional(pool)
    .await
}

/// Kos yang sedang mengizinkan bantuan.
pub async fn kos_dibantu(pool: &PgPool) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.id, o.nama FROM organisasi o WHERE EXISTS (
             SELECT FROM izin_bantuan z
             WHERE z.organisasi_id = o.id AND z.dicabut_pada IS NULL AND z.sampai > now())
         ORDER BY o.nama, o.id",
    )
    .fetch_all(pool)
    .await
}

// ── Pekerjaan harian ────────────────────────────────────────────────────────

/// Kabar yang perlu diterima owner hari ini. Kuncinya mencegah kabar ganda.
fn kabar(l: &Langganan, hari_ini: Date) -> Option<(String, String, String)> {
    let sampai = l.sampai?;
    let sisa = (sampai - hari_ini).get_days();
    let apa = if l.coba { "Masa coba" } else { "Langganan" };
    let (tahap, judul, isi) = match (l.keadaan(hari_ini), sisa) {
        (Keadaan::Aktif, 0..=1) => (
            "besok",
            format!("{apa} segera berakhir"),
            "Pilih paket supaya kos Anda tetap berjalan.",
        ),
        (Keadaan::Aktif, 2..=7) => (
            "sepekan",
            format!("{apa} berakhir dalam {sisa} hari"),
            "Buka halaman Langganan untuk memilih paket.",
        ),
        (Keadaan::Tenggang, _) => (
            "tenggang",
            format!("{apa} sudah berakhir"),
            "Kos Anda masih berjalan beberapa hari lagi. Setelah itu datanya hanya bisa dibaca.",
        ),
        (Keadaan::Berakhir, _) => (
            "berakhir",
            "Kos Anda sekarang hanya-baca".to_owned(),
            "Data tetap aman dan bisa diunduh. Pilih paket untuk melanjutkan.",
        ),
        _ => return None,
    };
    Some((format!("langganan:{sampai}:{tahap}"), judul, isi.to_owned()))
}

/// Selama langganan berbayar belum dibuka, owner tidak punya cara membayar.
/// Jadi masa berlakunya diperpanjang, supaya tidak ada kos yang terkunci.
async fn perpanjang_selama_tutup(pool: &PgPool, hari_ini: Date) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE langganan SET sampai = $1::date + 30
         WHERE sampai <= $1::date + 7 AND EXISTS (SELECT FROM pengaturan_platform WHERE cara_bayar = '')",
    )
    .bind(hari_ini.to_sqlx())
    .execute(pool)
    .await?;
    Ok(())
}

/// Ingatkan owner, dan pindahkan ke paket Gratis kos kecil yang tidak
/// melanjutkan, pada hari terakhir sebelum terkunci. Aman dipanggil berulang.
pub async fn harian(pool: &PgPool, hari_ini: Date) -> Result<(), sqlx::Error> {
    perpanjang_selama_tutup(pool, hari_ini).await?;
    let dekat: Vec<Uuid> = sqlx::query_scalar(
        "SELECT organisasi_id FROM langganan WHERE sampai <= $1::date + 7 ORDER BY organisasi_id",
    )
    .bind(hari_ini.to_sqlx())
    .fetch_all(pool)
    .await?;
    for organisasi in dekat {
        let mut tx = pool.begin().await?;
        antre(&mut tx, organisasi).await?;
        let l = kunci(&mut tx, organisasi).await?;
        let i = isi(&mut tx, organisasi).await?;
        let turun = l.terkunci_setelah().is_some_and(|k| hari_ini >= k)
            && Paket::Gratis.muat(i.kamar, i.penjaga);
        if turun {
            jadikan_gratis(&mut tx, organisasi).await?;
        }
        tx.commit().await?;
        let kabar = if turun {
            l.sampai.map(|s| {
                (
                    format!("langganan:{s}:gratis"),
                    "Kos Anda sekarang memakai paket Gratis".to_owned(),
                    "Semua data tetap ada. Paket bisa diganti kapan saja.".to_owned(),
                )
            })
        } else {
            kabar(&l, hari_ini)
        };
        if let Some((kunci, judul, isi)) = kabar {
            kabari(pool, organisasi, Some(kunci), judul, isi).await?;
        }
    }
    Ok(())
}

/// Kabar untuk semua owner. Tidak ada pelaku, karena datangnya dari Tom Kos.
pub async fn kabari(
    pool: &PgPool,
    organisasi: Uuid,
    kunci: Option<String>,
    judul: String,
    isi: String,
) -> Result<(), sqlx::Error> {
    let mut ruang = Ruang::mulai(pool, organisasi, Uuid::nil()).await?;
    let kabar = Kabar {
        jenis: Jenis::Langganan,
        judul,
        isi,
        tujuan: "/langganan".to_owned(),
        kunci,
        pengumuman: None,
    };
    ruang.kabari(Penerima::Owner, &kabar).await?;
    ruang.simpan().await
}

/// Saringan SQL untuk kos yang belum terkunci. Kos hanya-baca tidak menerbitkan
/// tagihan dan tidak mengirim pengingat.
pub(crate) fn belum_terkunci(kolom: &str) -> String {
    format!(
        "EXISTS (SELECT FROM langganan l WHERE l.organisasi_id = {kolom} AND (l.sampai IS NULL
             OR l.sampai + {TENGGANG_HARI} >= (now() AT TIME ZONE 'Asia/Jakarta')::date))"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn owner_dikabari_bertahap() {
        let l = Langganan {
            paket: Paket::Pro,
            coba: true,
            sampai: Some(date(2027, 1, 31)),
        };
        let judul = |h: Date| kabar(&l, h).map(|(_, judul, _)| judul);
        assert_eq!(judul(date(2027, 1, 23)), None);
        assert_eq!(
            judul(date(2027, 1, 24)).as_deref(),
            Some("Masa coba berakhir dalam 7 hari")
        );
        assert_eq!(
            judul(date(2027, 1, 31)).as_deref(),
            Some("Masa coba segera berakhir")
        );
        assert_eq!(
            judul(date(2027, 2, 7)).as_deref(),
            Some("Masa coba sudah berakhir")
        );
        assert_eq!(
            judul(date(2027, 2, 8)).as_deref(),
            Some("Kos Anda sekarang hanya-baca")
        );
    }
}
