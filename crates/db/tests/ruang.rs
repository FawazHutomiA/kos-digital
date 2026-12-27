use jiff::Timestamp;
use kos_db::{MIGRASI, akun, kos::IsiTipe, ruang::Ruang};
use kos_domain::{
    akun::Identitas,
    kos::{JenisBarang, Zona},
};
use sqlx::PgPool;
use uuid::Uuid;

async fn owner(pool: &PgPool, email: &str, kos: &str) -> sqlx::Result<(Uuid, Uuid)> {
    let identitas = Identitas::Email(email.into());
    let pengguna = akun::daftar(pool, email, &identitas, "hash", kos)
        .await?
        .expect("email baru");
    let organisasi = akun::organisasi(pool, pengguna).await?[0].id;
    let mut ruang = Ruang::mulai(pool, organisasi, pengguna).await?;
    let properti = ruang.buat_properti("Melati", Zona::Wib, 1).await?;
    let isi = IsiTipe {
        nama: "Standar".into(),
        lebar_cm: 300,
        panjang_cm: 400,
        harga: 0,
        barang: vec![JenisBarang::Ac],
    };
    let tipe = ruang.buat_tipe(properti, &isi).await?;
    let hari_ini = Zona::Wib.tanggal(Timestamp::now());
    ruang
        .tambah_kamar(properti, tipe, &[(1, "101".into())], hari_ini)
        .await?;
    ruang.catat("properti_dibuat", "Melati").await?;
    ruang.simpan().await?;
    Ok((pengguna, organisasi))
}

/// Query di sini sengaja tidak menyebut organisasi sama sekali.
#[sqlx::test(migrator = "MIGRASI")]
async fn query_tanpa_filter_tidak_membuka_organisasi_lain(pool: PgPool) -> sqlx::Result<()> {
    let (pengguna_a, a) = owner(&pool, "a@kos.id", "Kos A").await?;
    let (_, b) = owner(&pool, "b@kos.id", "Kos B").await?;

    let mut ruang = Ruang::mulai(&pool, a, pengguna_a).await?;
    for tabel in [
        "keanggotaan",
        "properti",
        "tipe_kamar",
        "kamar",
        "barang",
        "log_audit",
        "langganan",
    ] {
        let milik: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT DISTINCT organisasi_id FROM {tabel}"
        )))
        .fetch_all(ruang.koneksi())
        .await?;
        assert_eq!(milik, [a], "{tabel}");
    }
    let nama: Vec<String> = sqlx::query_scalar("SELECT nama FROM pengguna")
        .fetch_all(ruang.koneksi())
        .await?;
    assert_eq!(nama, ["a@kos.id"]);

    // Menulis atas nama organisasi lain juga ditolak.
    let curang = sqlx::query("INSERT INTO properti (organisasi_id, nama) VALUES ($1, 'x')")
        .bind(b)
        .execute(ruang.koneksi())
        .await;
    assert!(curang.is_err());
    drop(ruang);

    // Pembatasannya berakhir bersama transaksi, tidak menempel di sambungan.
    let jumlah: i64 = sqlx::query_scalar("SELECT count(*) FROM properti")
        .fetch_one(&pool)
        .await?;
    assert_eq!(jumlah, 2);
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn rahasia_dan_riwayat_terkunci_bagi_aplikasi(pool: PgPool) -> sqlx::Result<()> {
    let (pengguna, a) = owner(&pool, "a@kos.id", "Kos A").await?;
    for perintah in [
        "SELECT kata_sandi FROM pengguna",
        "SELECT token_hash FROM sesi",
        "SELECT token_hash FROM undangan",
        "SELECT token_hash FROM tautan_sandi",
        "SELECT * FROM percobaan",
        "UPDATE keanggotaan SET peran = 'owner'",
        "UPDATE log_audit SET aksi = 'lain'",
        "DELETE FROM log_audit",
        "DELETE FROM kamar",
        "DELETE FROM barang",
        "DELETE FROM penghuni",
        "DELETE FROM kontrak",
        "DELETE FROM pemeriksaan_barang",
        "UPDATE potongan_jaminan SET jumlah = 1",
        "UPDATE penghuni SET keanggotaan_id = NULL",
        "UPDATE langganan SET paket = 'pro'",
        "INSERT INTO faktur (organisasi_id, paket, bulan, kamar, harga, dibuat_oleh)
         VALUES (organisasi_aktif(), 'pro', 1, 1, 1, organisasi_aktif())",
        "UPDATE faktur SET status = 'lunas'",
        "UPDATE izin_bantuan SET sampai = now()",
        "DELETE FROM akses_bantuan",
        "UPDATE akses_bantuan SET rute = ''",
        "SELECT * FROM admin_platform",
        "SELECT * FROM pengaturan_platform",
        "SELECT * FROM log_platform",
    ] {
        let mut ruang = Ruang::mulai(&pool, a, pengguna).await?;
        let galat = sqlx::query(perintah)
            .execute(ruang.koneksi())
            .await
            .expect_err(perintah);
        let kode = galat.as_database_error().and_then(|d| d.code());
        assert_eq!(kode.as_deref(), Some("42501"), "{perintah}: {galat}");
    }
    Ok(())
}

/// Tabel baru yang lupa diberi Row-Level Security menggagalkan uji ini.
#[sqlx::test(migrator = "MIGRASI")]
async fn semua_tabel_memakai_row_level_security(pool: PgPool) -> sqlx::Result<()> {
    let tanpa: Vec<String> = sqlx::query_scalar(
        "SELECT relname::text FROM pg_class
         WHERE relnamespace = 'public'::regnamespace AND relkind = 'r' AND NOT relrowsecurity
         ORDER BY relname",
    )
    .fetch_all(&pool)
    .await?;
    // Keduanya tidak berisi data pelanggan, dan aplikasi tidak diberi akses ke sana.
    assert_eq!(tanpa, ["_sqlx_migrations", "detak_layanan"]);
    Ok(())
}
