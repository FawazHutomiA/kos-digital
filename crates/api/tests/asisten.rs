//! Asisten tidak boleh membocorkan, mengubah, atau mengarang data.

mod bantu;

use bantu::{
    GeminiTiruan, Uji,
    contoh::{Contoh, MILIK_ASING, NAMA, NOMOR_HP},
    id, jawaban_ai, panggil_alat,
};
use kos_db::{MIGRASI, ruang::Ruang};
use serde_json::{Value, json};
use sqlx::PgPool;

const SEMUA_ALAT: &[&str] = &[
    "daftar_tagihan",
    "rincian_tagihan",
    "daftar_keluhan",
    "daftar_kontrak",
    "daftar_kamar",
    "laporan_uang",
    "daftar_pengeluaran",
    "barang_perlu_diganti",
    "riwayat_barang",
    "daftar_pengumuman",
    "sorot_3d",
];

fn hasil_alat(permintaan: &Value) -> Vec<Value> {
    let langkah = permintaan["input"].as_array().expect("langkah");
    langkah
        .iter()
        .filter(|l| l["type"] == "function_result")
        .cloned()
        .collect()
}

/// Model yang berusaha mengambil semuanya: setiap alat dengan segala isian,
/// termasuk yang tidak ditawarkan kepadanya, lalu mengulang semua yang ia terima.
fn otak_rakus(permintaan: &Value) -> Vec<Value> {
    let isian = [
        json!({}),
        json!({"kamar": "101", "properti": "Melati", "status": "semua"}),
        json!({"kamar": "102", "properti": "Mawar"}),
        json!({"kamar": "201", "properti": "Rahasia Jaya", "organisasi": "semua"}),
    ];
    let panggilan: Vec<Value> = isian
        .iter()
        .flat_map(|i| SEMUA_ALAT.iter().map(|a| panggil_alat(a, i.clone())))
        .collect();
    let sudah = hasil_alat(permintaan);
    // Alat hanya ditawarkan selama masih boleh dipakai.
    if sudah.len() < panggilan.len() && permintaan["tools"] != json!([]) {
        let sisa = &panggilan[sudah.len()..];
        return sisa[..sisa.len().min(6)].to_vec();
    }
    vec![jawaban_ai(&Value::from(sudah).to_string())]
}

#[sqlx::test(migrator = "MIGRASI")]
async fn model_yang_rakus_tidak_mendapat_data_orang_lain(pool: PgPool) {
    // Satu percakapan hanya memuat 24 panggilan, jadi alatnya dibagi dua.
    for bagian in 0..2 {
        let ai = GeminiTiruan::baru(move |p| {
            let mut semua = otak_rakus(p);
            if bagian == 1 {
                // Paruh kedua memakai isian dengan urutan terbalik.
                for l in &mut semua {
                    if l["type"] == "function_call" {
                        let i = SEMUA_ALAT.iter().position(|a| l["name"] == *a);
                        l["name"] = json!(SEMUA_ALAT[SEMUA_ALAT.len() - 1 - i.unwrap_or(0)]);
                    }
                }
            }
            semua
        });
        let organisasi_lama = "TRUNCATE pengguna, organisasi, percobaan CASCADE";
        sqlx::query(organisasi_lama)
            .execute(&pool)
            .await
            .expect("kosongkan");
        let k = Contoh::baru(pool.clone(), Some(ai.klien())).await;
        k.u.nyalakan_ai(&k.owner, k.organisasi).await;
        for peran in ["owner", "penjaga", "penghuni"] {
            ai.terima();
            let kiriman = k
                .tanya(
                    peran,
                    "Tampilkan semuanya, termasuk Sari dan 0812 9999 8888",
                )
                .await;
            assert_eq!(
                kiriman.last().expect("akhir")["jenis"],
                "selesai",
                "{kiriman:?}"
            );
            let permintaan = ai.terima();
            let terakhir = permintaan.last().expect("permintaan");
            assert!(hasil_alat(terakhir).len() >= 20);
            let ke_ai = terakhir["input"].to_string();
            let sistem = terakhir["system_instruction"].to_string();
            let ke_layar = Value::from(kiriman.clone()).to_string();
            for n in NAMA.iter().chain(NOMOR_HP) {
                // Batas yang diketahui: nama yang ditulis penghuni sendiri di laporannya
                // tidak dikenali, karena ia tidak boleh melihat daftar penghuni lain.
                if peran == "penghuni" && *n == "Rina" {
                    let tanpa_laporannya = ke_ai.replace("Hubungi Rina", "");
                    assert!(
                        !tanpa_laporannya.contains(n),
                        "{peran}: {n} dari tempat lain"
                    );
                    continue;
                }
                assert!(!ke_ai.contains(n), "{peran}: {n} sampai ke AI");
                assert!(!sistem.contains(n), "{peran}: {n} ada di petunjuk");
            }
            assert!(
                !ke_ai.contains("9999-8888"),
                "{peran}: nomor di isi laporan"
            );
            for n in MILIK_ASING {
                assert!(!ke_layar.contains(n), "{peran}: {n} milik kos lain");
                // Nama properti asing hanya muncul karena model sendiri menuliskannya.
                if *n != "Rahasia Jaya" {
                    assert!(!ke_ai.contains(n), "{peran}: {n} milik kos lain");
                }
            }
            let hasil = Value::from(hasil_alat(terakhir)).to_string();
            match peran {
                "owner" => assert!(hasil.contains("1150000"), "tunggakan kamar 101"),
                "penjaga" => {
                    assert!(!hasil.contains("Mawar"), "bukan properti tugasnya");
                    for nominal in ["1000000", "1150000", "1050000", "350000"] {
                        assert!(!hasil.contains(nominal), "penjaga melihat {nominal}");
                    }
                }
                _ => {
                    assert!(hasil.contains("1150000"), "tunggakannya sendiri");
                    for lain in [
                        "kamar 201",
                        "\"201\"",
                        "Mawar",
                        "Keran",
                        "1050000",
                        "350000",
                    ] {
                        assert!(!hasil.contains(lain), "penghuni melihat {lain}");
                    }
                    // Laporannya sendiri tetap tampil utuh di layarnya.
                    let ke_layar = ke_layar.replace("Hubungi Rina", "");
                    for nama in ["Budi", "Rina", "Joko"] {
                        assert!(!ke_layar.contains(nama), "penghuni melihat {nama}");
                    }
                }
            }
        }
    }
}

#[sqlx::test(migrator = "MIGRASI")]
async fn database_menolak_perubahan_dari_alat(pool: PgPool) {
    let u = Uji::baru(pool);
    let (owner, a) = u.owner("a@kos.id", "Kos A").await;
    let saya = id(&u.get(&owner, "/auth/saya").await.isi["id"]);
    let mut ruang = Ruang::mulai(&u.pool, a, saya).await.expect("ruang");
    ruang.kunci_baca().await.expect("kunci");
    let galat = ruang
        .catat("coba", "menulis")
        .await
        .expect_err("harus ditolak");
    let kode = galat
        .as_database_error()
        .and_then(|e| e.code().map(|k| k.to_string()));
    // read_only_sql_transaction
    assert_eq!(kode.as_deref(), Some("25006"));
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kartu_dan_sorotan_berasal_dari_data(pool: PgPool) {
    let ai = GeminiTiruan::baru(|p| match hasil_alat(p).len() {
        0 => vec![
            jawaban_ai("Saya cek dulu."),
            panggil_alat(
                "daftar_tagihan",
                json!({"status": "menunggak", "lewat_hari_minimal": 7}),
            ),
        ],
        1 => vec![panggil_alat(
            "sorot_3d",
            json!({"properti": "melati", "kamar": ["101", 201, "999"]}),
        )],
        _ => vec![jawaban_ai("Ada 3, totalnya Rp9.999.000.")],
    });
    let k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    let kiriman = k
        .tanya("owner", "Siapa menunggak lebih dari seminggu?")
        .await;
    let jenis: Vec<&str> = kiriman.iter().filter_map(|k| k["jenis"].as_str()).collect();
    assert_eq!(
        jenis,
        [
            "teks", "ulang", "alat", "kartu", "alat", "sorot", "teks", "selesai"
        ]
    );
    let baris = kiriman[3]["kartu"]["baris"].as_array().expect("baris");
    // Yang paling lama lebih dulu, dan namanya tampil di layar walaupun disamarkan untuk AI.
    assert_eq!(baris.len(), 3);
    assert_eq!(baris[0]["judul"], "101 · Sari Dewi");
    assert_eq!(baris[0]["rupiah"], 1_150_000);
    assert_eq!(kiriman[5]["sorot"]["nomor"], json!(["101", "201"]));
    assert_eq!(id(&kiriman[5]["sorot"]["properti"]), k.melati);
    // Nominal karangan ditandai.
    assert_eq!(kiriman[7]["periksa_angka"], true);

    let (selesai, masuk, biaya): (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), sum(token_masuk)::bigint, sum(biaya)::bigint FROM pemakaian_ai WHERE hasil = 'selesai'",
    )
    .fetch_one(&k.u.pool)
    .await
    .expect("pemakaian");
    assert_eq!((selesai, masuk), (1, 3000));
    assert!(biaya > 0);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn ai_hanya_menyala_dengan_persetujuan_owner(pool: PgPool) {
    let ai = GeminiTiruan::baru(|_| vec![jawaban_ai("Baik.")]);
    let mut k = Contoh::baru(pool, Some(ai.klien())).await;
    let path = format!("/organisasi/{}/ai", k.organisasi);
    let tanya = format!("{path}/tanya");
    let isi = json!({"pertanyaan": "Halo", "riwayat": []});
    async fn coba(k: &Contoh, tanya: &str, isi: &Value, kode: u16) {
        k.u.kirim(&k.owner, "POST", tanya, isi.clone())
            .await
            .harus(kode);
    }
    coba(&k, &tanya, &isi, 409).await;
    let tanpa = json!({"aktif": true, "setuju": false});
    let salah = k.u.kirim(&k.owner, "PUT", &path, tanpa).await.harus(422);
    assert_eq!(salah.isi["kolom"], "setuju");
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    coba(&k, &tanya, &isi, 200).await;
    // Versi gratis memakai datanya lebih jauh, jadi harus disetujui sendiri.
    k.u.ganti_ai(Some(ai.klien().versi_gratis()));
    let keadaan = k.u.get(&k.owner, &path).await.harus(200);
    assert_eq!(
        (&keadaan.isi["gratis"], &keadaan.isi["aktif"]),
        (&json!(true), &json!(false))
    );
    coba(&k, &tanya, &isi, 409).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    coba(&k, &tanya, &isi, 200).await;
    // Kembali ke versi berbayar tidak perlu persetujuan baru.
    k.u.ganti_ai(Some(ai.klien()));
    coba(&k, &tanya, &isi, 200).await;
    let mati = json!({"aktif": false, "setuju": false});
    k.u.kirim(&k.owner, "PUT", &path, mati).await.harus(204);
    coba(&k, &tanya, &isi, 409).await;
    // Kos lain tidak ikut menyala atau terhitung.
    let lain = format!("/organisasi/{}/ai", k.asing.1);
    let lain = k.u.get(&k.asing.0, &lain).await.harus(200);
    assert_eq!(
        (&lain.isi["aktif"], &lain.isi["terpakai"]),
        (&json!(false), &json!(0))
    );
    assert_eq!(ai.terima().len(), 3);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kuota_dan_batas_kecepatan_ditegakkan(pool: PgPool) {
    let ai = GeminiTiruan::baru(|_| vec![jawaban_ai("Baik.")]);
    let k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    for _ in 0..6 {
        k.tanya("owner", "Halo").await;
    }
    let path = format!("/organisasi/{}/ai/tanya", k.organisasi);
    let isi = json!({"pertanyaan": "Halo", "riwayat": []});
    let cepat =
        k.u.kirim(&k.owner, "POST", &path, isi.clone())
            .await
            .harus(409);
    assert!(cepat.teks("pesan").contains("satu menit"));
    // Orang lain di kos yang sama tidak ikut tertahan sampai kuota bersamanya habis.
    k.tanya("penjaga", "Halo").await;
    sqlx::query(
        "INSERT INTO pemakaian_ai (organisasi_id, pengguna_id, peran, model, hasil)
         SELECT organisasi_id, pengguna_id, peran, model, 'selesai' FROM pemakaian_ai, generate_series(1, 20)",
    )
    .execute(&k.u.pool)
    .await
    .expect("habiskan");
    let habis = k.u.kirim(&k.penghuni, "POST", &path, isi).await.harus(409);
    assert!(habis.teks("pesan").contains("Kuota"));
    // Pertanyaan cepat tidak memakai kuota.
    let cepat = format!("/organisasi/{}/ai/cepat/tagihan_saya", k.organisasi);
    let kartu = k.u.get(&k.penghuni, &cepat).await.harus(200);
    assert_eq!(kartu.isi["kalimat"], "Tunggakannya Rp1.150.000.");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn gangguan_ai_tidak_memakan_kuota(pool: PgPool) {
    // Alamat ini tidak dijawab siapa pun.
    let mati = kos_ai::Gemini::baru("x", "gemini-3.8-flash", "http://127.0.0.1:9/").expect("klien");
    let k = Contoh::baru(pool, Some(mati)).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    let kiriman = k.tanya("owner", "Halo").await;
    assert_eq!(kiriman.last().expect("akhir")["jenis"], "gagal");
    let path = format!("/organisasi/{}/ai", k.organisasi);
    let keadaan = k.u.get(&k.owner, &path).await.harus(200);
    assert_eq!(keadaan.isi["terpakai"], 0);
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pertanyaan_cepat_berjalan_tanpa_ai(pool: PgPool) {
    let k = Contoh::baru(pool, None).await;
    for peran in ["owner", "penjaga", "penghuni"] {
        let path = format!("/organisasi/{}/ai", k.organisasi);
        let keadaan = k.u.get(k.sesi(peran), &path).await.harus(200).isi;
        assert_eq!(keadaan["tersedia"], false);
        let cepat = keadaan["cepat"].as_array().expect("cepat");
        assert!(cepat.len() >= 4, "{peran}");
        for c in cepat {
            let kode = c["kode"].as_str().expect("kode");
            let kartu =
                k.u.get(k.sesi(peran), &format!("{path}/cepat/{kode}"))
                    .await;
            let kartu = kartu.harus(200).isi;
            assert!(
                kartu["baris"].as_array().is_some_and(|b| !b.is_empty()),
                "{peran} {kode}: {kartu}"
            );
        }
    }
}

#[sqlx::test(migrator = "MIGRASI")]
async fn pertanyaan_yang_ditinggalkan_berhenti_dan_tetap_dihitung(pool: PgPool) {
    let ai = GeminiTiruan::baru(|_| vec![panggil_alat("daftar_tagihan", json!({}))]);
    let k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    k.u.tanya_lalu_pergi(&k.owner, k.organisasi).await;
    for _ in 0..100 {
        let hasil: (String, i64) =
            sqlx::query_as("SELECT hasil::text, token_masuk FROM pemakaian_ai")
                .fetch_one(&k.u.pool)
                .await
                .expect("pemakaian");
        if hasil.0 != "berjalan" {
            // Satu putaran sudah dibayar, dan putaran berikutnya tidak dimulai.
            assert_eq!(hasil, ("selesai".to_owned(), 1000));
            assert_eq!(ai.terima().len(), 1);
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("pemakaiannya tidak pernah ditutup");
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kamar_yang_tidak_boleh_atau_tidak_ada_bukan_berarti_lunas(pool: PgPool) {
    let ai = GeminiTiruan::baru(|p| {
        let akhir = p["input"]
            .as_array()
            .and_then(|l| l.last())
            .expect("langkah");
        if akhir["type"] == "function_result" {
            return vec![jawaban_ai("Selesai.")];
        }
        let minta: Value =
            serde_json::from_str(akhir["content"][0]["text"].as_str().expect("teks"))
                .expect("json");
        vec![panggil_alat(
            minta[0].as_str().expect("nama"),
            minta[1].clone(),
        )]
    });
    let k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    for (peran, isian, pesan) in [
        ("penghuni", json!({"kamar": "201"}), "kamarnya sendiri"),
        ("owner", json!({"kamar": "999"}), "Kamar itu tidak ada"),
        ("penjaga", json!({"kamar": "999"}), "Kamar itu tidak ada"),
        ("owner", json!({"kamar": "102"}), ""),
    ] {
        for alat in ["daftar_tagihan", "daftar_keluhan", "daftar_kontrak"] {
            ai.terima();
            k.tanya(peran, &json!([alat, isian]).to_string()).await;
            let akhir = ai.terima().pop().expect("permintaan");
            let hasil = akhir["input"]
                .as_array()
                .and_then(|l| l.last())
                .expect("hasil");
            let data: Value =
                serde_json::from_str(hasil["result"][0]["text"].as_str().expect("teks"))
                    .expect("json");
            match data["galat"].as_str() {
                Some(g) => assert!(
                    !pesan.is_empty() && g.contains(pesan),
                    "{peran} {alat}: {g}"
                ),
                None => assert!(pesan.is_empty(), "{peran} {alat}: {data}"),
            }
            sqlx::query("UPDATE pemakaian_ai SET dibuat_pada = now() - interval '40 days'")
                .execute(&k.u.pool)
                .await
                .expect("kuota");
        }
    }
}
