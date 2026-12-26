mod bantu;

use bantu::{SANDI, Uji};
use kos_db::MIGRASI;
use serde_json::{Value, json};
use sqlx::PgPool;

const HP: &str = "0812-3456-7890";

#[sqlx::test(migrator = "MIGRASI")]
async fn owner_mendaftar_masuk_dan_keluar(pool: PgPool) {
    let u = Uji::baru(pool);
    let (sesi, _) = u.owner("Budi@Kos.id", "Kos Budi").await;
    let saya = u.get(&sesi, "/auth/saya").await.harus(200);
    assert_eq!(saya.isi["email"], "budi@kos.id");
    assert_eq!(saya.isi["organisasi"][0]["peran"], "owner");

    let ganda =
        json!({"nama": "Lain", "email": "budi@kos.id", "kata_sandi": SANDI, "organisasi": "X"});
    u.kirim("", "POST", "/auth/daftar", ganda).await.harus(409);
    u.masuk("budi@kos.id", "kata-sandi-salah").await.harus(401);
    u.masuk("tidakada@kos.id", SANDI).await.harus(401);

    let kedua = u.masuk("BUDI@kos.id", SANDI).await.harus(204);
    let kedua = kedua.cookie.expect("cookie");
    let daftar = u.get(&kedua, "/auth/sesi").await.harus(200);
    assert_eq!(daftar.isi.as_array().map(Vec::len), Some(2));

    // Keluar hanya mengakhiri sesi yang dipakai.
    u.kirim(&sesi, "POST", "/auth/keluar", Value::Null)
        .await
        .harus(204);
    u.get(&sesi, "/auth/saya").await.harus(401);
    u.get(&kedua, "/auth/saya").await.harus(200);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn isian_yang_salah_menyebut_kolomnya(pool: PgPool) {
    let u = Uji::baru(pool);
    let dasar = json!({"nama": "A", "email": "a@kos.id", "kata_sandi": SANDI, "organisasi": "Kos"});
    for (kolom, salah) in [
        ("nama", "  "),
        ("email", "081234567890"),
        ("kata_sandi", "pendek"),
        ("organisasi", ""),
    ] {
        let mut isi = dasar.clone();
        isi[kolom] = salah.into();
        let jawaban = u.kirim("", "POST", "/auth/daftar", isi).await.harus(422);
        assert_eq!(jawaban.isi["kolom"], kolom);
    }
    let rusak = u.kirim("", "POST", "/auth/daftar", json!({})).await;
    assert_eq!(rusak.harus(400).isi["kode"], "isian_salah");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn penjaga_masuk_tanpa_email_lewat_undangan(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let melati = u.properti(&owner, kos, "Melati").await;
    let mawar = u.properti(&owner, kos, "Mawar").await;
    let token = u.undang(&owner, kos, "penjaga", &[melati]).await;

    let isi = u
        .kirim("", "POST", "/undangan/periksa", json!({"token": token}))
        .await
        .harus(200)
        .isi;
    assert_eq!(isi, json!({"organisasi": "Kos A", "peran": "penjaga"}));
    let penjaga = u.terima(&token, HP).await.harus(204).cookie.expect("masuk");

    // Penulisan nomor yang berbeda tetap akun yang sama.
    u.masuk("+62 812 3456 7890", SANDI).await.harus(204);

    let path = format!("/organisasi/{kos}/properti");
    let terlihat = u.get(&penjaga, &path).await.harus(200).isi;
    assert_eq!(
        terlihat,
        json!([{"id": melati, "nama": "Melati", "jumlah_lantai": 1, "jumlah_kamar": 1}])
    );

    // Penjaga mengundang penghuni di properti tugasnya saja, dan tidak mengundang peran lain.
    let kontrak = u.kontrak(&owner, kos, melati).await;
    u.undang_penghuni(&penjaga, kos, kontrak).await;
    let luar = u.kontrak(&owner, kos, mawar).await;
    let path = format!("/organisasi/{kos}/kontrak/{luar}");
    let luar = bantu::id(&u.get(&owner, &path).await.harus(200).isi["penghuni"]);
    let path = format!("/organisasi/{kos}/penghuni/{luar}/undangan");
    u.kirim(&penjaga, "POST", &path, Value::Null)
        .await
        .harus(404);
    let undangan = format!("/organisasi/{kos}/undangan");
    for (isi, kode) in [
        (json!({"peran": "penjaga", "properti": [melati]}), 403),
        (json!({"peran": "owner", "properti": []}), 403),
    ] {
        u.kirim(&penjaga, "POST", &undangan, isi).await.harus(kode);
    }
    // Penghuni selalu diundang lewat datanya, supaya akunnya tersambung.
    let isi = json!({"peran": "penghuni", "properti": [melati]});
    let jawaban = u.kirim(&owner, "POST", &undangan, isi).await.harus(422);
    assert_eq!(jawaban.isi["kolom"], "peran");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn undangan_terpakai_kedaluwarsa_atau_batal_ditolak(pool: PgPool) -> sqlx::Result<()> {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;

    let terpakai = u.undang(&owner, kos, "penjaga", &[]).await;
    // Dua orang membuka tautan yang sama pada saat bersamaan.
    let (satu, dua) = tokio::join!(
        u.terima(&terpakai, "081200000001"),
        u.terima(&terpakai, "081200000002")
    );
    let mut kode = [satu.kode.as_u16(), dua.kode.as_u16()];
    kode.sort_unstable();
    assert_eq!(kode, [204, 410]);

    let batal = u.undang(&owner, kos, "penjaga", &[]).await;
    let path = format!("/organisasi/{kos}/undangan");
    let daftar = u.get(&owner, &path).await.harus(200).isi;
    assert_eq!(daftar.as_array().map(Vec::len), Some(1));
    let hapus = format!("{path}/{}", bantu::id(&daftar[0]["id"]));
    u.kirim(&owner, "DELETE", &hapus, Value::Null)
        .await
        .harus(204);

    let basi = u.undang(&owner, kos, "penjaga", &[]).await;
    sqlx::query(
        "UPDATE undangan SET kedaluwarsa = now() - interval '1 second' WHERE dipakai_pada IS NULL",
    )
    .execute(&u.pool)
    .await?;

    for token in [&terpakai, &batal, &basi, "ngawur"] {
        let isi = json!({"token": token});
        u.kirim("", "POST", "/undangan/periksa", isi.clone())
            .await
            .harus(410);
        u.kirim(&owner, "POST", "/undangan/gabung", isi)
            .await
            .harus(410);
        u.terima(token, HP).await.harus(410);
    }
    // Undangan yang gagal tidak meninggalkan akun.
    u.masuk(HP, SANDI).await.harus(401);
    Ok(())
}

#[sqlx::test(migrator = "MIGRASI")]
async fn mencabut_akses_langsung_mengakhiri_sesi(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let melati = u.properti(&owner, kos, "Melati").await;
    let token = u.undang(&owner, kos, "penjaga", &[melati]).await;
    let penjaga = u.terima(&token, HP).await.harus(204).cookie.expect("masuk");
    let kontrak = u.kontrak(&owner, kos, melati).await;
    let titipan = u.undang_penghuni(&penjaga, kos, kontrak).await;

    let id = u.anggota(&owner, kos, HP).await;
    let path = format!("/organisasi/{kos}/anggota/{id}");
    u.kirim(&owner, "DELETE", &path, Value::Null)
        .await
        .harus(204);
    u.get(&penjaga, "/auth/saya").await.harus(401);
    u.terima(&titipan, "081200000009").await.harus(410);

    // Akunnya masih ada, tetapi tidak lagi membuka kos itu.
    let lagi = u.masuk(HP, SANDI).await.harus(204).cookie.expect("masuk");
    let saya = u.get(&lagi, "/auth/saya").await.harus(200);
    assert_eq!(saya.isi["organisasi"], json!([]));
    let properti = format!("/organisasi/{kos}/properti");
    u.get(&lagi, &properti).await.harus(404);

    // Orang yang sama boleh diundang lagi, tanpa membawa penugasan lama.
    let token = u.undang(&owner, kos, "penjaga", &[]).await;
    let isi = json!({"token": token});
    u.kirim(&lagi, "POST", "/undangan/gabung", isi)
        .await
        .harus(204);
    assert_eq!(u.get(&lagi, &properti).await.harus(200).isi, json!([]));

    // Owner tidak bisa menurunkan dirinya sendiri lewat undangan.
    let token = u.undang(&owner, kos, "penjaga", &[]).await;
    let isi = json!({"token": token});
    u.kirim(&owner, "POST", "/undangan/gabung", isi)
        .await
        .harus(409);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn organisasi_tidak_pernah_kehilangan_owner(pool: PgPool) {
    let u = Uji::baru(pool);
    let (a, kos) = u.owner("a@kos.id", "Kos A").await;
    let token = u.undang(&a, kos, "owner", &[]).await;
    let b = u.terima(&token, "b@kos.id").await.harus(204);
    let b = b.cookie.expect("masuk");
    let jalur = async |nama| {
        let id = u.anggota(&a, kos, nama).await;
        format!("/organisasi/{kos}/anggota/{id}")
    };
    let (path_a, path_b) = (jalur("a@kos.id").await, jalur("b@kos.id").await);

    u.kirim(&a, "DELETE", &path_a, Value::Null).await.harus(409);
    let (satu, dua) = tokio::join!(
        u.kirim(&a, "DELETE", &path_b, Value::Null),
        u.kirim(&b, "DELETE", &path_a, Value::Null)
    );
    let berhasil = [satu.kode, dua.kode]
        .iter()
        .filter(|k| k.is_success())
        .count();
    assert_eq!(berhasil, 1);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn percobaan_masuk_dibatasi(pool: PgPool) {
    let u = Uji::baru(pool);
    u.owner("a@kos.id", "Kos A").await;
    let coba = async |ip, sandi: &str| {
        let isi = json!({"identitas": "a@kos.id", "kata_sandi": sandi});
        u.kirim_dari(ip, "", "POST", "/auth/masuk", isi).await.kode
    };
    // Masuk yang berhasil tidak ikut dihitung.
    for _ in 0..6 {
        assert_eq!(coba("10.0.0.1", SANDI).await, 204);
    }
    for _ in 0..5 {
        assert_eq!(coba("10.0.0.1", "kata-sandi-salah").await, 401);
    }
    assert_eq!(coba("10.0.0.1", SANDI).await, 429);
    // Orang lain tidak bisa mengunci pemilik akun dari alamat berbeda.
    assert_eq!(coba("10.0.0.2", SANDI).await, 204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kata_sandi_baru_lewat_tautan_owner(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, kos) = u.owner("a@kos.id", "Kos A").await;
    let token = u.undang(&owner, kos, "penjaga", &[]).await;
    let penjaga = u.terima(&token, HP).await.harus(204).cookie.expect("masuk");
    let id = u.anggota(&owner, kos, HP).await;
    let path = format!("/organisasi/{kos}/anggota/{id}/tautan-sandi");
    let minta = async || u.kirim(&owner, "POST", &path, Value::Null).await;
    let pakai = async |token: &str| {
        let isi = json!({"token": token, "kata_sandi": "kata-sandi-baru"});
        u.kirim("", "POST", "/auth/sandi-baru", isi).await
    };

    let lama = minta().await.harus(201).teks("token");
    let token = minta().await.harus(201).teks("token");
    pakai(&lama).await.harus(410);
    pakai(&token).await.harus(204);
    pakai(&token).await.harus(410);
    u.get(&penjaga, "/auth/saya").await.harus(401);
    u.masuk(HP, SANDI).await.harus(401);
    let penjaga = u.masuk(HP, "kata-sandi-baru").await.harus(204);
    let penjaga = penjaga.cookie.expect("masuk");

    // Begitu akunnya dipakai di organisasi lain, owner A tidak bisa lagi
    // mengambil alih, termasuk dengan tautan yang sudah telanjur dibuat.
    let telanjur = minta().await.harus(201).teks("token");
    let isi = json!({"nama": "Kos Penjaga"});
    u.kirim(&penjaga, "POST", "/organisasi", isi)
        .await
        .harus(201);
    pakai(&telanjur).await.harus(410);
    minta().await.harus(409);

    let sendiri = u.anggota(&owner, kos, "a@kos.id").await;
    let path = format!("/organisasi/{kos}/anggota/{sendiri}/tautan-sandi");
    u.kirim(&owner, "POST", &path, Value::Null).await.harus(409);
}

/// Browser membaca beberapa hal sekaligus. Jawabannya tidak boleh tertukar.
#[sqlx::test(migrator = "MIGRASI")]
async fn permintaan_serentak_tidak_tertukar(pool: PgPool) {
    let u = Uji::baru(pool);
    let (a, kos_a) = u.owner("a@kos.id", "Kos A").await;
    let (b, _) = u.owner("b@kos.id", "Kos B").await;
    let token = json!({"token": u.undang(&a, kos_a, "penjaga", &[]).await});
    for _ in 0..50 {
        let (saya_a, saya_b, undangan, anggota) = tokio::join!(
            u.get(&a, "/auth/saya"),
            u.get(&b, "/auth/saya"),
            u.kirim("", "POST", "/undangan/periksa", token.clone()),
            u.anggota(&a, kos_a, "a@kos.id"),
        );
        assert_eq!(saya_a.harus(200).isi["email"], "a@kos.id");
        assert_eq!(saya_b.harus(200).isi["email"], "b@kos.id");
        assert_eq!(undangan.harus(200).isi["organisasi"], "Kos A");
        assert!(!anggota.is_nil());
    }
}
