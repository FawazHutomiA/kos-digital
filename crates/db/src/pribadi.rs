//! Hak pemilik data pribadi: meminta salinan dan penghapusan.
//!
//! Baris yang ditunjuk riwayat dan keuangan kos tidak dihapus, tetapi dikosongkan
//! sehingga tidak bisa dikaitkan lagi dengan orangnya. Berjalan sebagai pemilik
//! tabel, karena `kos_aplikasi` sengaja tidak bisa mengubah riwayat.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

const NAMA_AKUN: &str = "Akun dihapus";
const NAMA_PENGHUNI: &str = "Penghuni dihapus";

/// Semua data tentang satu akun, dalam bentuk JSON. Data orang lain dan isi
/// pembukuan kos tidak ikut.
pub async fn salinan(pool: &PgPool, pengguna: Uuid) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT jsonb_pretty(jsonb_build_object(
             'dibuat_pada', now(),
             'akun', (SELECT jsonb_build_object('nama', p.nama, 'email', p.email, 'nomor_hp', p.nomor_hp,
                             'terdaftar_pada', p.dibuat_pada, 'kabar_email', p.kabar_email,
                             'verifikasi_dua_langkah', EXISTS (SELECT FROM dua_langkah d
                                 WHERE d.pengguna_id = p.id AND d.aktif_pada IS NOT NULL))
                      FROM pengguna p WHERE p.id = $1),
             'perangkat', (SELECT coalesce(jsonb_agg(jsonb_build_object('nama', s.perangkat,
                                  'masuk_pada', s.dibuat_pada, 'terakhir_dipakai', s.terakhir_dipakai)
                                  ORDER BY s.id), '[]')
                           FROM sesi s WHERE s.pengguna_id = $1),
             'keanggotaan', (SELECT coalesce(jsonb_agg(jsonb_build_object('kos', o.nama, 'peran', k.peran,
                                    'sejak', k.dibuat_pada, 'berakhir', k.dicabut_pada) ORDER BY k.id), '[]')
                             FROM keanggotaan k JOIN organisasi o ON o.id = k.organisasi_id
                             WHERE k.pengguna_id = $1),
             'penghuni', (SELECT coalesce(jsonb_agg(jsonb_build_object('kos', o.nama, 'nama', h.nama,
                                 'nomor_hp', h.nomor_hp, 'wali_nama', h.wali_nama,
                                 'wali_nomor_hp', h.wali_nomor_hp, 'persetujuan_pada', h.persetujuan_pada,
                                 'kontrak', (
                 SELECT coalesce(jsonb_agg(jsonb_build_object('properti', r.nama, 'kamar', m.nomor,
                                 'status', c.status, 'mulai', c.mulai, 'sampai', c.sampai,
                                 'keluar', c.berakhir, 'jaminan', c.jaminan, 'pembayaran', (
                     SELECT coalesce(jsonb_agg(jsonb_build_object('tanggal', b.tanggal, 'jumlah', b.jumlah,
                                     'cara', b.metode, 'status', b.status, 'nomor_kuitansi', b.nomor_kuitansi,
                                     'dikembalikan', (SELECT coalesce(sum(g.jumlah), 0) FROM pengembalian g
                                         WHERE g.pembayaran_id = b.id AND g.status <> 'gagal'),
                                     'ada_bukti', b.berkas_id IS NOT NULL) ORDER BY b.id), '[]')
                     FROM pembayaran b WHERE b.kontrak_id = c.id)) ORDER BY c.id), '[]')
                 FROM kontrak c JOIN kamar m ON m.id = c.kamar_id JOIN properti r ON r.id = m.properti_id
                 WHERE c.penghuni_id = h.id)) ORDER BY h.id), '[]')
                          FROM penghuni h JOIN keanggotaan k ON k.id = h.keanggotaan_id
                          JOIN organisasi o ON o.id = h.organisasi_id WHERE k.pengguna_id = $1),
             'keluhan', (SELECT coalesce(jsonb_agg(jsonb_build_object('kos', o.nama, 'isi', q.isi,
                                'status', q.status, 'dilaporkan_pada', q.dibuat_pada) ORDER BY q.id), '[]')
                         FROM keluhan q JOIN organisasi o ON o.id = q.organisasi_id WHERE q.pelapor_id = $1),
             'riwayat', (SELECT coalesce(jsonb_agg(jsonb_build_object('kos', o.nama, 'tindakan', l.aksi,
                                'waktu', l.waktu) ORDER BY l.id), '[]')
                         FROM log_audit l JOIN organisasi o ON o.id = l.organisasi_id WHERE l.pelaku_id = $1)
         ))",
    )
    .bind(pengguna)
    .fetch_one(pool)
    .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum HapusAkun {
    /// Kontrak milik orang itu yang data penghuninya masih disimpan kosnya.
    Berhasil(Vec<(Uuid, Uuid)>),
    /// Kos tanpa owner lain harus ditutup atau diserahkan dulu.
    MasihOwner,
    /// Hak admin platform hanya bisa dicabut dari perintah.
    Admin,
}

/// Nama anggota yang disalin ke riwayat dan kabar di satu kos.
async fn samarkan_nama(
    db: &mut PgConnection,
    organisasi: &[Uuid],
    nama: &str,
) -> Result<(), sqlx::Error> {
    for perintah in [
        "UPDATE log_audit SET sasaran = 'akun yang sudah dihapus'
         WHERE organisasi_id = ANY($1) AND sasaran = $2
           AND aksi IN ('akses_dicabut', 'anggota_diatur', 'tautan_sandi_dibuat')",
        "UPDATE notifikasi SET isi = 'Dicatat akun yang sudah dihapus.'
         WHERE organisasi_id = ANY($1) AND isi = 'Dicatat ' || $2 || '.'",
    ] {
        sqlx::query(perintah)
            .bind(organisasi)
            .bind(nama)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

pub async fn hapus_akun(pool: &PgPool, pengguna: Uuid) -> Result<HapusAkun, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Owner lain di kos yang sama ikut terkunci, supaya dua owner tidak bisa
    // pergi bersamaan dan meninggalkan kosnya tanpa pemilik.
    sqlx::query(
        "SELECT FROM keanggotaan WHERE peran = 'owner' AND dicabut_pada IS NULL AND organisasi_id IN (
             SELECT organisasi_id FROM keanggotaan WHERE pengguna_id = $1)
         ORDER BY id FOR UPDATE",
    )
    .bind(pengguna)
    .execute(&mut *tx)
    .await?;
    let (nama, admin, sendirian): (String, bool, bool) = sqlx::query_as(
        "SELECT p.nama, EXISTS (SELECT FROM admin_platform a WHERE a.pengguna_id = p.id),
                EXISTS (SELECT FROM keanggotaan k JOIN organisasi o ON o.id = k.organisasi_id
                        WHERE k.pengguna_id = p.id AND k.peran = 'owner' AND k.dicabut_pada IS NULL
                          AND o.hapus_pada IS NULL
                          AND NOT EXISTS (SELECT FROM keanggotaan l
                              WHERE l.organisasi_id = o.id AND l.id <> k.id
                                AND l.peran = 'owner' AND l.dicabut_pada IS NULL))
         FROM pengguna p WHERE p.id = $1 FOR UPDATE OF p",
    )
    .bind(pengguna)
    .fetch_one(&mut *tx)
    .await?;
    if admin {
        return Ok(HapusAkun::Admin);
    }
    if sendirian {
        return Ok(HapusAkun::MasihOwner);
    }
    let organisasi: Vec<Uuid> =
        sqlx::query_scalar("SELECT organisasi_id FROM keanggotaan WHERE pengguna_id = $1")
            .bind(pengguna)
            .fetch_all(&mut *tx)
            .await?;
    samarkan_nama(&mut tx, &organisasi, &nama).await?;
    let diminta: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "WITH h AS (
             UPDATE penghuni p SET minta_hapus_pada = now() FROM keanggotaan k
             WHERE k.id = p.keanggotaan_id AND k.pengguna_id = $1 AND p.dihapus_pada IS NULL
             RETURNING p.id
         )
         SELECT DISTINCT ON (c.penghuni_id) c.organisasi_id, c.id
         FROM kontrak c JOIN h ON h.id = c.penghuni_id ORDER BY c.penghuni_id, c.id DESC",
    )
    .bind(pengguna)
    .fetch_all(&mut *tx)
    .await?;
    for perintah in [
        "INSERT INTO log_audit (organisasi_id, pelaku_id, aksi)
         SELECT organisasi_id, $1, 'akun_dihapus' FROM keanggotaan
         WHERE pengguna_id = $1 AND dicabut_pada IS NULL",
        "DELETE FROM penugasan WHERE keanggotaan_id IN (SELECT id FROM keanggotaan WHERE pengguna_id = $1)",
        "UPDATE keanggotaan SET dicabut_pada = now(), lihat_nominal = false
         WHERE pengguna_id = $1 AND dicabut_pada IS NULL",
        "UPDATE undangan SET dibatalkan_pada = now()
         WHERE dibuat_oleh = $1 AND dipakai_pada IS NULL AND dibatalkan_pada IS NULL",
        "UPDATE akses_bantuan SET admin = 'Akun dihapus' WHERE admin_id = $1",
        "DELETE FROM notifikasi WHERE pengguna_id = $1",
        "DELETE FROM sesi WHERE pengguna_id = $1",
        "DELETE FROM tautan_sandi WHERE pengguna_id = $1",
        "DELETE FROM dua_langkah WHERE pengguna_id = $1",
    ] {
        sqlx::query(perintah)
            .bind(pengguna)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE pengguna SET nama = $2, email = NULL, nomor_hp = NULL, kata_sandi = '',
                kabar_email = false, dihapus_pada = now() WHERE id = $1",
    )
    .bind(pengguna)
    .bind(NAMA_AKUN)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(HapusAkun::Berhasil(diminta))
}

#[derive(Debug, PartialEq, Eq)]
pub enum HapusPenghuni {
    Berhasil,
    TidakAda,
    /// Masih punya kontrak yang berjalan atau menunggu persetujuan.
    MasihTinggal,
}

/// Kosongkan data seorang penghuni di satu kos. Jumlah uangnya tetap ada, karena
/// itu pembukuan kosnya. Bukti transfernya dilepas, lalu dihapus jadwal harian.
/// Peran pelaku harus sudah diperiksa sebelum memanggil ini.
pub async fn hapus_penghuni(
    pool: &PgPool,
    organisasi: Uuid,
    penghuni: Uuid,
    pelaku: Uuid,
) -> Result<HapusPenghuni, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let orang: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT nama, keanggotaan_id FROM penghuni
         WHERE id = $1 AND organisasi_id = $2 AND dihapus_pada IS NULL FOR UPDATE",
    )
    .bind(penghuni)
    .bind(organisasi)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((nama, anggota)) = orang else {
        return Ok(HapusPenghuni::TidakAda);
    };
    let tinggal: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kontrak WHERE penghuni_id = $1 AND status IN ('usulan', 'aktif'))",
    )
    .bind(penghuni)
    .fetch_one(&mut *tx)
    .await?;
    if tinggal {
        return Ok(HapusPenghuni::MasihTinggal);
    }
    sqlx::query(
        "UPDATE penghuni SET nama = $2, nomor_hp = NULL, wali_nama = NULL, wali_nomor_hp = NULL,
                keanggotaan_id = NULL, minta_hapus_pada = NULL, dihapus_pada = now() WHERE id = $1",
    )
    .bind(penghuni)
    .bind(NAMA_PENGHUNI)
    .execute(&mut *tx)
    .await?;
    // Keterangan bebas di kontraknya sendiri bisa menyebut namanya.
    for perintah in [
        "UPDATE kontrak SET alasan_batal = replace(alasan_batal, $2, '…') WHERE penghuni_id = $1",
        "UPDATE tagihan SET alasan_batal = replace(alasan_batal, $2, '…')
         WHERE kontrak_id IN (SELECT id FROM kontrak WHERE penghuni_id = $1)",
        "UPDATE potongan_jaminan SET keterangan = replace(keterangan, $2, '…')
         WHERE kontrak_id IN (SELECT id FROM kontrak WHERE penghuni_id = $1)",
        "UPDATE pengembalian SET alasan = replace(alasan, $2, '…')
         WHERE pembayaran_id IN (SELECT b.id FROM pembayaran b JOIN kontrak k ON k.id = b.kontrak_id
                                 WHERE k.penghuni_id = $1)",
        "UPDATE pembayaran SET alasan = replace(alasan, $2, '…'), berkas_id = NULL
         WHERE kontrak_id IN (SELECT id FROM kontrak WHERE penghuni_id = $1)",
    ] {
        sqlx::query(perintah)
            .bind(penghuni)
            .bind(&nama)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE undangan SET dibatalkan_pada = now()
         WHERE penghuni_id = $1 AND dipakai_pada IS NULL AND dibatalkan_pada IS NULL",
    )
    .bind(penghuni)
    .execute(&mut *tx)
    .await?;
    if let Some(anggota) = anggota {
        // Akunnya milik orang itu sendiri, jadi hanya aksesnya ke kos ini yang
        // berakhir. Wali yang masih punya penghuni lain di sini tetap bisa masuk.
        sqlx::query(
            "UPDATE keanggotaan k SET dicabut_pada = now()
             WHERE k.id = $1 AND k.peran = 'penghuni' AND k.dicabut_pada IS NULL
               AND NOT EXISTS (SELECT FROM penghuni p WHERE p.keanggotaan_id = k.id)",
        )
        .bind(anggota)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM notifikasi n USING keanggotaan k
             WHERE k.id = $1 AND k.dicabut_pada IS NOT NULL
               AND n.organisasi_id = k.organisasi_id AND n.pengguna_id = k.pengguna_id",
        )
        .bind(anggota)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO log_audit (organisasi_id, pelaku_id, aksi) VALUES ($1, $2, 'penghuni_dihapus')",
    )
    .bind(organisasi)
    .bind(pelaku)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(HapusPenghuni::Berhasil)
}
