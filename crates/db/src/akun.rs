//! Akun dan sesi. Berjalan sebagai pemilik tabel karena organisasinya belum
//! diketahui. Data milik pelanggan ada di [`crate::ruang`].

use jiff::{Timestamp, civil::Date};
use kos_domain::{
    akun::{Identitas, Peran},
    kos::Zona,
    langganan::Keadaan,
};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    kos::Tanggal,
    langganan::{self, LanggananDb},
};

pub const UMUR_SESI_HARI: i32 = 30;

#[derive(Debug, Clone, FromRow)]
pub struct Pengguna {
    pub id: Uuid,
    pub nama: String,
    pub email: Option<String>,
    pub nomor_hp: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Organisasi {
    pub id: Uuid,
    pub nama: String,
    #[sqlx(try_from = "String")]
    pub peran: PeranDb,
    #[sqlx(flatten)]
    pub langganan: LanggananDb,
    /// Hari semua data kos ini dihapus, bila owner sudah menutupnya.
    #[sqlx(try_from = "Tanggal")]
    pub hapus_pada: Option<Date>,
}

/// Jembatan antara enum PostgreSQL dan aturan di `kos-domain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeranDb(pub Peran);

impl TryFrom<String> for PeranDb {
    type Error = sqlx::Error;

    fn try_from(teks: String) -> Result<Self, sqlx::Error> {
        Peran::dari_teks(&teks)
            .map(Self)
            .ok_or_else(|| sqlx::Error::Decode(format!("peran tidak dikenal: {teks}").into()))
    }
}

/// Buat akun, organisasi, dan keanggotaan owner sekaligus.
/// Kosong bila email atau nomornya sudah terdaftar.
pub async fn daftar(
    pool: &PgPool,
    nama: &str,
    identitas: &Identitas,
    kata_sandi: &str,
    organisasi: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let Some(pengguna) = buat_pengguna(&mut tx, nama, identitas, kata_sandi).await? else {
        return Ok(None);
    };
    isi_organisasi(&mut tx, pengguna, organisasi).await?;
    tx.commit().await?;
    Ok(Some(pengguna))
}

/// Masa coba hanya sekali untuk setiap orang, jadi usaha berikutnya mulai dari
/// paket Gratis. Kosong bila usaha yang ia buat sebelumnya belum berlangganan.
pub async fn buat_organisasi(
    pool: &PgPool,
    pengguna: Uuid,
    nama: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Dua permintaan bersamaan dari orang yang sama menjadi bergiliran.
    sqlx::query("SELECT FROM pengguna WHERE id = $1 FOR UPDATE")
        .bind(pengguna)
        .execute(&mut *tx)
        .await?;
    let berbayar: Vec<bool> = sqlx::query_scalar(
        "SELECT NOT l.coba AND l.paket <> 'gratis' FROM keanggotaan k
         JOIN langganan l ON l.organisasi_id = k.organisasi_id
         JOIN log_audit a ON a.organisasi_id = k.organisasi_id
              AND a.aksi = 'organisasi_dibuat' AND a.pelaku_id = $1
         WHERE k.pengguna_id = $1 AND k.peran = 'owner' AND k.dicabut_pada IS NULL",
    )
    .bind(pengguna)
    .fetch_all(&mut *tx)
    .await?;
    if berbayar.contains(&false) {
        return Ok(None);
    }
    let id = isi_organisasi(&mut tx, pengguna, nama).await?;
    if !berbayar.is_empty() {
        langganan::jadikan_gratis(&mut tx, id).await?;
    }
    tx.commit().await?;
    Ok(Some(id))
}

async fn buat_pengguna(
    db: &mut PgConnection,
    nama: &str,
    identitas: &Identitas,
    kata_sandi: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO pengguna (nama, email, nomor_hp, kata_sandi) VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(nama)
    .bind(identitas.email())
    .bind(identitas.nomor_hp())
    .bind(kata_sandi)
    .fetch_optional(db)
    .await
}

async fn isi_organisasi(
    db: &mut PgConnection,
    pengguna: Uuid,
    nama: &str,
) -> Result<Uuid, sqlx::Error> {
    let id: Uuid = sqlx::query_scalar("INSERT INTO organisasi (nama) VALUES ($1) RETURNING id")
        .bind(nama)
        .fetch_one(&mut *db)
        .await?;
    sqlx::query(
        "INSERT INTO keanggotaan (organisasi_id, pengguna_id, peran) VALUES ($1, $2, 'owner')",
    )
    .bind(id)
    .bind(pengguna)
    .execute(&mut *db)
    .await?;
    catat(db, id, pengguna, "organisasi_dibuat", nama).await?;
    Ok(id)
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

/// Akun dan hash kata sandinya.
pub async fn kata_sandi(
    pool: &PgPool,
    identitas: &Identitas,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as("SELECT id, kata_sandi FROM pengguna WHERE email = $1 OR nomor_hp = $2")
        .bind(identitas.email())
        .bind(identitas.nomor_hp())
        .fetch_optional(pool)
        .await
}

/// Organisasi yang masih diikuti pengguna.
pub async fn organisasi(pool: &PgPool, pengguna: Uuid) -> Result<Vec<Organisasi>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.id, o.nama, k.peran::text AS peran, l.paket::text AS paket, l.coba, l.sampai,
                o.hapus_pada
         FROM keanggotaan k JOIN organisasi o ON o.id = k.organisasi_id
         JOIN langganan l ON l.organisasi_id = k.organisasi_id
         WHERE k.pengguna_id = $1 AND k.dicabut_pada IS NULL
         ORDER BY o.nama, o.id",
    )
    .bind(pengguna)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone, FromRow)]
pub struct Keanggotaan {
    pub id: Uuid,
    #[sqlx(try_from = "String")]
    pub peran: PeranDb,
    pub lihat_nominal: bool,
    #[sqlx(flatten)]
    pub langganan: LanggananDb,
}

/// Kosong bila bukan anggota atau aksesnya sudah dicabut.
pub async fn keanggotaan(
    pool: &PgPool,
    pengguna: Uuid,
    organisasi: Uuid,
) -> Result<Option<Keanggotaan>, sqlx::Error> {
    sqlx::query_as(
        "SELECT k.id, k.peran::text AS peran, k.lihat_nominal, l.paket::text AS paket, l.coba, l.sampai
         FROM keanggotaan k JOIN langganan l ON l.organisasi_id = k.organisasi_id
         WHERE k.pengguna_id = $1 AND k.organisasi_id = $2 AND k.dicabut_pada IS NULL",
    )
    .bind(pengguna)
    .bind(organisasi)
    .fetch_optional(pool)
    .await
}

// ── Sesi ────────────────────────────────────────────────────────────────────

pub async fn buat_sesi(
    pool: &PgPool,
    pengguna: Uuid,
    token_hash: &[u8],
    perangkat: &str,
    dua_langkah: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO sesi (pengguna_id, token_hash, perangkat, kedaluwarsa, dua_langkah)
         VALUES ($1, $2, $3, now() + make_interval(days => $4), $5)",
    )
    .bind(pengguna)
    .bind(token_hash)
    .bind(perangkat)
    .bind(UMUR_SESI_HARI)
    .bind(dua_langkah)
    .execute(pool)
    .await?;
    Ok(())
}

pub struct SesiMasuk {
    pub id: Uuid,
    /// Dibuka dengan kode dari aplikasi autentikator, bukan hanya kata sandi.
    pub dua_langkah: bool,
    pub pengguna: Pengguna,
}

/// Sesi yang masih berlaku beserta pemiliknya.
pub async fn sesi(pool: &PgPool, token_hash: &[u8]) -> Result<Option<SesiMasuk>, sqlx::Error> {
    #[derive(FromRow)]
    struct Baris {
        sesi_id: Uuid,
        dua_langkah: bool,
        basi: bool,
        #[sqlx(flatten)]
        pengguna: Pengguna,
    }
    let baris: Option<Baris> = sqlx::query_as(
        "SELECT s.id AS sesi_id, s.dua_langkah, s.terakhir_dipakai < now() - interval '1 hour' AS basi,
                p.id, p.nama, p.email, p.nomor_hp
         FROM sesi s JOIN pengguna p ON p.id = s.pengguna_id
         WHERE s.token_hash = $1 AND s.kedaluwarsa > now()",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    let Some(baris) = baris else { return Ok(None) };
    // Cukup sekali sejam, supaya membaca halaman tidak selalu menulis ke database.
    if baris.basi {
        sqlx::query("UPDATE sesi SET terakhir_dipakai = now() WHERE id = $1")
            .bind(baris.sesi_id)
            .execute(pool)
            .await?;
    }
    Ok(Some(SesiMasuk {
        id: baris.sesi_id,
        dua_langkah: baris.dua_langkah,
        pengguna: baris.pengguna,
    }))
}

#[derive(Debug, FromRow)]
pub struct Sesi {
    pub id: Uuid,
    pub perangkat: String,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub dibuat_pada: Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub terakhir_dipakai: Timestamp,
}

pub async fn daftar_sesi(pool: &PgPool, pengguna: Uuid) -> Result<Vec<Sesi>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, perangkat, dibuat_pada, terakhir_dipakai FROM sesi
         WHERE pengguna_id = $1 AND kedaluwarsa > now()
         ORDER BY terakhir_dipakai DESC, id DESC",
    )
    .bind(pengguna)
    .fetch_all(pool)
    .await
}

/// Salah bila sesi itu tidak ada atau milik orang lain.
pub async fn hapus_sesi(pool: &PgPool, pengguna: Uuid, sesi: Uuid) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query("DELETE FROM sesi WHERE id = $1 AND pengguna_id = $2")
        .bind(sesi)
        .bind(pengguna)
        .execute(pool)
        .await?;
    Ok(hasil.rows_affected() == 1)
}

// ── Undangan ────────────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
pub struct IsiUndangan {
    pub organisasi: String,
    #[sqlx(try_from = "String")]
    pub peran: PeranDb,
}

const BERLAKU: &str =
    "u.dipakai_pada IS NULL AND u.dibatalkan_pada IS NULL AND u.kedaluwarsa > now()";

pub async fn undangan(
    pool: &PgPool,
    token_hash: &[u8],
) -> Result<Option<IsiUndangan>, sqlx::Error> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT o.nama AS organisasi, u.peran::text AS peran
         FROM undangan u JOIN organisasi o ON o.id = u.organisasi_id
         WHERE u.token_hash = $1 AND {BERLAKU}"
    )))
    .bind(token_hash)
    .fetch_optional(pool)
    .await
}

pub enum Penerima<'a> {
    /// Sudah masuk dengan akunnya sendiri.
    Lama(Uuid),
    Baru {
        nama: &'a str,
        identitas: &'a Identitas,
        kata_sandi: &'a str,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum HasilTerima {
    Berhasil(Uuid),
    /// Sudah dipakai, dibatalkan, kedaluwarsa, atau tidak pernah ada.
    TidakBerlaku,
    SudahAnggota,
    /// Email atau nomornya dipakai akun lain. Pemiliknya harus masuk dulu.
    SudahTerdaftar,
    /// Paket kosnya tidak bisa menambah penjaga lagi.
    PenjagaPenuh,
    /// Kosnya hanya-baca karena langganannya berakhir.
    Terkunci,
}

pub async fn terima_undangan(
    pool: &PgPool,
    token_hash: &[u8],
    penerima: Penerima<'_>,
) -> Result<HasilTerima, sqlx::Error> {
    // Setiap jalan keluar tanpa commit membatalkan semuanya, termasuk tanda dipakai.
    let mut tx = pool.begin().await?;
    let undangan: Option<(Uuid, Uuid, String, Option<Uuid>)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE undangan u SET dipakai_pada = now() WHERE u.token_hash = $1 AND {BERLAKU}
         RETURNING u.id, u.organisasi_id, u.peran::text, u.penghuni_id"
        )))
        .bind(token_hash)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((undangan, organisasi, peran, penghuni)) = undangan else {
        return Ok(HasilTerima::TidakBerlaku);
    };
    langganan::antre(&mut tx, organisasi).await?;
    let l = langganan::kunci(&mut tx, organisasi).await?;
    if l.keadaan(Zona::Wib.tanggal(Timestamp::now())) == Keadaan::Berakhir {
        return Ok(HasilTerima::Terkunci);
    }
    if peran == Peran::Penjaga.teks() {
        let isi = langganan::isi(&mut tx, organisasi).await?;
        if l.paket.batas_penjaga().is_some_and(|b| isi.penjaga >= b) {
            return Ok(HasilTerima::PenjagaPenuh);
        }
    }
    let pengguna = match penerima {
        Penerima::Lama(id) => id,
        Penerima::Baru {
            nama,
            identitas,
            kata_sandi,
        } => match buat_pengguna(&mut tx, nama, identitas, kata_sandi).await? {
            Some(id) => id,
            None => return Ok(HasilTerima::SudahTerdaftar),
        },
    };
    // Anggota yang pernah dicabut boleh diundang lagi. Yang masih aktif tidak,
    // supaya owner tidak menurunkan perannya sendiri tanpa sengaja. Kecuali akun
    // penghuni yang disambungkan ke data penghuni: perannya tidak berubah.
    let anggota: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO keanggotaan AS k (organisasi_id, pengguna_id, peran)
         VALUES ($1, $2, $3::text::peran)
         ON CONFLICT (organisasi_id, pengguna_id) DO UPDATE
         SET peran = EXCLUDED.peran, lihat_nominal = false, dicabut_pada = NULL
         WHERE k.dicabut_pada IS NOT NULL OR ($4::uuid IS NOT NULL AND k.peran = 'penghuni')
         RETURNING k.id",
    )
    .bind(organisasi)
    .bind(pengguna)
    .bind(&peran)
    .bind(penghuni)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(anggota) = anggota else {
        return Ok(HasilTerima::SudahAnggota);
    };
    sqlx::query(
        "INSERT INTO penugasan (organisasi_id, keanggotaan_id, properti_id)
         SELECT organisasi_id, $2, properti_id FROM undangan_properti WHERE undangan_id = $1",
    )
    .bind(undangan)
    .bind(anggota)
    .execute(&mut *tx)
    .await?;
    if let Some(penghuni) = penghuni {
        // Undangan lama yang tercecer tidak boleh merebut data penghuni yang
        // sudah tersambung ke akun lain.
        let hasil = sqlx::query(
            "UPDATE penghuni p SET keanggotaan_id = $2 WHERE p.id = $1 AND NOT EXISTS (
                 SELECT FROM keanggotaan k WHERE k.id = p.keanggotaan_id AND k.dicabut_pada IS NULL)",
        )
        .bind(penghuni)
        .bind(anggota)
        .execute(&mut *tx)
        .await?;
        if hasil.rows_affected() == 0 {
            return Ok(HasilTerima::TidakBerlaku);
        }
    }
    sqlx::query("UPDATE undangan SET dipakai_oleh = $2 WHERE id = $1")
        .bind(undangan)
        .bind(pengguna)
        .execute(&mut *tx)
        .await?;
    catat(&mut tx, organisasi, pengguna, "undangan_diterima", &peran).await?;
    tx.commit().await?;
    Ok(HasilTerima::Berhasil(pengguna))
}

// ── Kata sandi baru ─────────────────────────────────────────────────────────

/// Tautan dari admin platform, untuk owner yang lupa kata sandinya.
/// Salah bila akunnya tidak ada.
pub async fn tautan_sandi_admin(
    pool: &PgPool,
    identitas: &Identitas,
    token_hash: &[u8],
) -> Result<bool, sqlx::Error> {
    let hasil = sqlx::query(
        "INSERT INTO tautan_sandi (token_hash, pengguna_id, kedaluwarsa)
         SELECT $3, id, now() + interval '1 day' FROM pengguna WHERE email = $1 OR nomor_hp = $2",
    )
    .bind(identitas.email())
    .bind(identitas.nomor_hp())
    .bind(token_hash)
    .execute(pool)
    .await?;
    Ok(hasil.rows_affected() == 1)
}

/// Ganti kata sandi dan akhiri semua sesi. Salah bila tautannya tidak berlaku.
pub async fn sandi_baru(
    pool: &PgPool,
    token_hash: &[u8],
    kata_sandi: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Syarat owner diperiksa lagi saat dipakai, karena akunnya bisa saja sudah
    // bergabung ke organisasi lain setelah tautan dibuat.
    let tautan: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "DELETE FROM tautan_sandi
         WHERE token_hash = $1 AND kedaluwarsa > now()
           AND (organisasi_id IS NULL OR hanya_di_organisasi(pengguna_id, organisasi_id))
         RETURNING pengguna_id, organisasi_id",
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((pengguna, organisasi)) = tautan else {
        return Ok(false);
    };
    sqlx::query("UPDATE pengguna SET kata_sandi = $2 WHERE id = $1")
        .bind(pengguna)
        .bind(kata_sandi)
        .execute(&mut *tx)
        .await?;
    for hapus in [
        "DELETE FROM sesi WHERE pengguna_id = $1",
        "DELETE FROM tautan_sandi WHERE pengguna_id = $1",
    ] {
        sqlx::query(hapus).bind(pengguna).execute(&mut *tx).await?;
    }
    if let Some(organisasi) = organisasi {
        catat(&mut tx, organisasi, pengguna, "kata_sandi_diganti", "").await?;
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn hash_kata_sandi(pool: &PgPool, pengguna: Uuid) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT kata_sandi FROM pengguna WHERE id = $1")
        .bind(pengguna)
        .fetch_one(pool)
        .await
}

/// Pemiliknya sendiri mengganti kata sandi. Perangkat lain dikeluarkan.
pub async fn ganti_kata_sandi(
    pool: &PgPool,
    pengguna: Uuid,
    sesi: Uuid,
    kata_sandi: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE pengguna SET kata_sandi = $2 WHERE id = $1")
        .bind(pengguna)
        .bind(kata_sandi)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sesi WHERE pengguna_id = $1 AND id <> $2")
        .bind(pengguna)
        .bind(sesi)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM tautan_sandi WHERE pengguna_id = $1")
        .bind(pengguna)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// Salah bila email atau nomornya dipakai akun lain.
pub async fn atur_profil(
    pool: &PgPool,
    pengguna: Uuid,
    nama: &str,
    email: Option<&str>,
    nomor_hp: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let hasil =
        sqlx::query("UPDATE pengguna SET nama = $2, email = $3, nomor_hp = $4 WHERE id = $1")
            .bind(pengguna)
            .bind(nama)
            .bind(email)
            .bind(nomor_hp)
            .execute(pool)
            .await;
    match hasil {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
        Err(e) => Err(e),
    }
}

/// Dijalankan setiap hari. Yang kedaluwarsa sudah ditolak sebelum dihapus.
pub async fn bersihkan(pool: &PgPool) -> Result<(), sqlx::Error> {
    for hapus in [
        "DELETE FROM sesi WHERE kedaluwarsa < now()",
        "DELETE FROM tautan_sandi WHERE kedaluwarsa < now()",
        "DELETE FROM percobaan WHERE waktu < now() - interval '1 day'",
    ] {
        sqlx::query(hapus).execute(pool).await?;
    }
    Ok(())
}
