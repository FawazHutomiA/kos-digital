//! Verifikasi dua langkah, ganti kata sandi, dan penjagaan akun.

mod bantu;

use bantu::{Jawaban, SANDI, Uji, id};
use kos_db::{MIGRASI, dua_langkah};
use kos_domain::akun::Identitas;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn masuk(u: &Uji, kode: Option<&str>) -> Jawaban {
    let isi = json!({"identitas": "a@kos.id", "kata_sandi": SANDI, "kode": kode});
    u.kirim("", "POST", "/auth/masuk", isi).await
}

#[sqlx::test(migrator = "MIGRASI")]
async fn masuk_perlu_kode_setelah_dua_langkah_menyala(pool: PgPool) {
    let u = Uji::baru(pool);
    let (sesi, _) = u.owner("a@kos.id", "Kos A").await;
    let akun = id(&u.get(&sesi, "/auth/saya").await.harus(200).isi["id"]);
    let lain = u.masuk("a@kos.id", SANDI).await.harus(204);
    let lain = lain.cookie.expect("cookie");
    let mulai = |sandi: &str| {
        let isi = json!({"kata_sandi": sandi});
        u.kirim(&sesi, "POST", "/akun/dua-langkah", isi)
    };

    let salah = mulai("bukan-kata-sandinya").await.harus(422);
    assert_eq!(salah.isi["kolom"], "kata_sandi");
    mulai(SANDI).await.harus(200);
    // Belum dibuktikan, jadi belum berlaku.
    masuk(&u, None).await.harus(204);
    let isi = json!({"kode": "000000"});
    let salah = u.kirim(&sesi, "POST", "/akun/dua-langkah/aktifkan", isi);
    assert_eq!(salah.await.harus(422).isi["kolom"], "kode");

    let cadangan = u.dua_langkah(&sesi).await;
    assert_eq!(cadangan.len(), 10);
    mulai(SANDI).await.harus(409);
    // Perangkat lain masuk tanpa kode, jadi dikeluarkan. Yang ini tetap.
    u.get(&lain, "/auth/saya").await.harus(401);
    u.get(&sesi, "/auth/saya").await.harus(200);

    let tanya = masuk(&u, None).await.harus(401);
    assert_eq!(tanya.isi["kode"], "kode_diperlukan");
    assert!(tanya.cookie.is_none());
    // Kata sandi yang salah tidak membocorkan bahwa akun ini memakai kode.
    let isi =
        json!({"identitas": "a@kos.id", "kata_sandi": "bukan-kata-sandinya", "kode": "123456"});
    let salah = u.kirim("", "POST", "/auth/masuk", isi).await.harus(401);
    assert_eq!(salah.isi["kode"], "masuk_gagal");

    let kode = u.kode(akun).await;
    let ditulis = format!("{} {}", &kode[..3], &kode[3..]);
    masuk(&u, Some(&ditulis)).await.harus(204);
    masuk(&u, Some(&kode)).await.harus(422);
    // Kode cadangan juga hanya sekali, dan boleh ditulis dengan huruf kecil.
    masuk(&u, Some(&cadangan[0].to_lowercase()))
        .await
        .harus(204);
    masuk(&u, Some(&cadangan[0])).await.harus(422);
    let d = u.get(&sesi, "/akun/dua-langkah").await.harus(200);
    assert_eq!(
        d.isi,
        json!({"aktif": true, "kode_cadangan": 9, "wajib": false})
    );

    let mati = |kode: Option<String>| {
        let isi = json!({"kata_sandi": SANDI, "kode": kode});
        u.kirim(&sesi, "POST", "/akun/dua-langkah/matikan", isi)
    };
    mati(None).await.harus(401);
    let kode = u.kode(akun).await;
    mati(Some(kode)).await.harus(204);
    masuk(&u, None).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kode_tidak_bisa_ditebak_terus(pool: PgPool) {
    let u = Uji::baru(pool);
    let (sesi, _) = u.owner("a@kos.id", "Kos A").await;
    let akun = id(&u.get(&sesi, "/auth/saya").await.harus(200).isi["id"]);
    let cadangan = u.dua_langkah(&sesi).await;
    for _ in 0..5 {
        masuk(&u, Some("AAAAAA")).await.harus(422);
    }
    // Setelah itu kode yang benar pun ditolak dulu.
    let kode = u.kode(akun).await;
    masuk(&u, Some(&kode)).await.harus(429);
    masuk(&u, Some(&cadangan[0])).await.harus(429);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn dua_langkah_bisa_dilepas_dari_perintah(pool: PgPool) {
    let u = Uji::baru(pool);
    let (sesi, _) = u.owner("a@kos.id", "Kos A").await;
    let akun = Identitas::Email("a@kos.id".into());
    assert!(!dua_langkah::lepas(&u.pool, &akun).await.expect("lepas"));
    u.dua_langkah(&sesi).await;
    assert!(dua_langkah::lepas(&u.pool, &akun).await.expect("lepas"));
    u.get(&sesi, "/auth/saya").await.harus(401);
    masuk(&u, None).await.harus(204);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kata_sandi_dan_profil_diganti_sendiri(pool: PgPool) {
    let u = Uji::baru(pool);
    let (sesi, _) = u.owner("a@kos.id", "Kos A").await;
    u.owner("b@kos.id", "Kos B").await;
    let lain = u.masuk("a@kos.id", SANDI).await.harus(204);
    let lain = lain.cookie.expect("cookie");
    let ganti = |lama: &str, baru: &str| {
        let isi = json!({"kata_sandi_lama": lama, "kata_sandi": baru});
        u.kirim(&sesi, "PUT", "/akun/kata-sandi", isi)
    };
    let salah = ganti("bukan-kata-sandinya", "sandi-yang-baru").await;
    assert_eq!(salah.harus(422).isi["kolom"], "kata_sandi_lama");
    let pendek = ganti(SANDI, "pendek").await.harus(422);
    assert_eq!(pendek.isi["kolom"], "kata_sandi");
    ganti(SANDI, "sandi-yang-baru").await.harus(204);
    u.get(&lain, "/auth/saya").await.harus(401);
    u.get(&sesi, "/auth/saya").await.harus(200);
    u.masuk("a@kos.id", SANDI).await.harus(401);
    u.masuk("a@kos.id", "sandi-yang-baru").await.harus(204);

    let atur = |email: Value, hp: Value, sandi: &str| {
        let isi = json!({"nama": "Budi", "email": email, "nomor_hp": hp, "kata_sandi": sandi});
        u.kirim(&sesi, "PUT", "/akun", isi)
    };
    let sandi = "sandi-yang-baru";
    for (email, hp, kolom) in [
        (json!("0812 3456 7890"), Value::Null, "email"),
        (Value::Null, json!("a@kos.id"), "nomor_hp"),
        (json!(" "), Value::Null, "email"),
    ] {
        let salah = atur(email, hp, sandi).await.harus(422);
        assert_eq!(salah.isi["kolom"], kolom);
    }
    atur(json!("b@kos.id"), Value::Null, sandi).await.harus(409);
    atur(json!("c@kos.id"), Value::Null, SANDI).await.harus(422);
    let hp = json!("0812 3456 7890");
    atur(json!("C@kos.id"), hp, sandi).await.harus(204);
    let saya = u.get(&sesi, "/auth/saya").await.harus(200);
    assert_eq!(saya.isi["nama"], "Budi");
    assert_eq!(saya.isi["email"], "c@kos.id");
    assert_eq!(saya.isi["nomor_hp"], "+6281234567890");
    u.masuk("081234567890", sandi).await.harus(204);
    // Tebakan kata sandi dari HP yang tertinggal juga dibatasi. Dua sudah
    // terpakai di atas, dari sepuluh yang boleh.
    for _ in 0..8 {
        ganti("tebakan-lain-lagi", "sandi-yang-baru")
            .await
            .harus(422);
    }
    ganti(sandi, "sandi-yang-lain").await.harus(429);
}
