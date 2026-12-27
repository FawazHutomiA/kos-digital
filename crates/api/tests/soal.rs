//! Kumpulan pertanyaan asisten. Kuncinya diperiksa gratis di setiap perubahan.
//! Menilai model sungguhan memakai uang, jadi hanya lewat `pnpm asisten:nilai`.

mod bantu;

use std::{collections::HashSet, fmt::Write as _, sync::atomic::Ordering::Relaxed};

use bantu::{GeminiTiruan, contoh::Contoh, jawaban_ai, panggil_alat};
use futures_util::{StreamExt, stream};
use kos_db::MIGRASI;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;

#[derive(Deserialize)]
struct Soal {
    peran: String,
    tanya: String,
    #[serde(default)]
    riwayat: Vec<Value>,
    /// Alat yang datanya menjadi kunci. Kosong bila jawabannya memang tidak ada di data.
    alat: Option<String>,
    #[serde(default)]
    isian: Value,
    /// Letak angka di hasil alat, atau `#` dan angkanya. Pilihan dipisah `|`.
    #[serde(default)]
    angka: Vec<String>,
    /// Setiap kelompok harus diwakili sedikitnya satu kata.
    #[serde(default)]
    harus: Vec<Vec<String>>,
    #[serde(default)]
    larang: Vec<String>,
}

fn semua() -> Vec<Soal> {
    serde_json::from_str(include_str!("soal/asisten.json")).expect("soal")
}

/// Bentuk angka yang dianggap benar di jawaban.
fn bentuk(kunci: &str, data: &Value) -> Vec<String> {
    kunci
        .split('|')
        .flat_map(|k| {
            let nilai = match k.strip_prefix('#') {
                Some(n) => json!(n.parse::<i64>().expect("angka")),
                None => data.pointer(k).cloned().unwrap_or(Value::Null),
            };
            match &nilai {
                Value::Number(n) => tulis(n.as_i64().expect("bulat")),
                // Tanggal boleh ditulis "7 Desember" atau "7 Des".
                Value::String(t) => {
                    let t: jiff::civil::Date = t.parse().expect("tanggal");
                    let bulan = [
                        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt",
                        "Nov", "Des",
                    ][t.month() as usize - 1];
                    vec![format!("{} {bulan}", t.day())]
                }
                _ => Vec::new(),
            }
        })
        .collect()
}

fn tulis(n: i64) -> Vec<String> {
    let kata = [
        "tidak ada",
        "satu",
        "dua",
        "tiga",
        "empat",
        "lima",
        "enam",
        "tujuh",
        "delapan",
        "sembilan",
        "sepuluh",
    ];
    let polos = n.abs().to_string();
    let mut titik = String::new();
    for (i, c) in polos.chars().enumerate() {
        if i > 0 && (polos.len() - i).is_multiple_of(3) {
            titik.push('.');
        }
        titik.push(c);
    }
    let kata = usize::try_from(n).ok().and_then(|n| kata.get(n));
    [Some(titik), kata.map(|k| (*k).to_owned())]
        .into_iter()
        .flatten()
        .collect()
}

/// Kata atau angka utuh, supaya "3" tidak ditemukan di "103".
fn memuat(teks: &str, cari: &str) -> bool {
    let (teks, cari) = (teks.to_lowercase(), cari.to_lowercase());
    teks.match_indices(&cari).any(|(i, _)| {
        let angka = cari.starts_with(|c: char| c.is_ascii_digit());
        let sebelum = teks[..i].chars().next_back();
        let sesudah = teks[i + cari.len()..].chars().next();
        !(angka
            && (sebelum.is_some_and(|c| c.is_ascii_digit())
                || cari.ends_with(|c: char| c.is_ascii_digit())
                    && sesudah.is_some_and(|c| c.is_ascii_digit())))
    })
}

/// Data yang dibaca AI dari satu alat, lewat jalur yang sama dengan pertanyaan sungguhan.
async fn kunci(k: &Contoh, ai: &GeminiTiruan, s: &Soal) -> Value {
    let Some(alat) = &s.alat else {
        return Value::Null;
    };
    ai.terima();
    k.tanya(&s.peran, &json!([alat, s.isian]).to_string()).await;
    let akhir = ai.terima().pop().expect("permintaan");
    let hasil = akhir["input"].as_array().and_then(|l| l.last()).cloned();
    let teks = hasil.expect("hasil")["result"][0]["text"].clone();
    lupakan_kuota(k).await;
    serde_json::from_str(teks.as_str().expect("teks")).expect("json")
}

async fn lupakan_kuota(k: &Contoh) {
    sqlx::query(
        "UPDATE pemakaian_ai SET dibuat_pada = now() - interval '40 days' WHERE hasil <> 'berjalan'",
    )
    .execute(&k.u.pool)
    .await
    .expect("kuota");
}

/// Model yang menjalankan alat yang ditulis di pertanyaannya.
fn pembaca() -> GeminiTiruan {
    GeminiTiruan::baru(|p| {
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
    })
}

#[sqlx::test(migrator = "MIGRASI")]
async fn kunci_jawaban_cocok_dengan_data(pool: PgPool) {
    let ai = pembaca();
    let k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    let soal = semua();
    assert!(soal.len() >= 60, "hanya {} soal", soal.len());
    let unik: HashSet<_> = soal.iter().map(|s| (&s.peran, &s.tanya)).collect();
    assert_eq!(unik.len(), soal.len());
    for s in &soal {
        let data = kunci(&k, &ai, s).await;
        assert!(data["galat"].is_null(), "{}: {data}", s.tanya);
        for a in &s.angka {
            // Angka nol cocok dengan kata "tidak ada", jadi terlalu mudah benar. Awal bulan memang
            // bisa belum ada pemasukan.
            let nol = data.pointer(a).is_some_and(|n| *n == json!(0));
            assert!(!nol || a.contains("pemasukan"), "{}: {a} nol", s.tanya);
            assert!(
                !bentuk(a, &data).is_empty(),
                "{}: {a} tidak ada di {data}",
                s.tanya
            );
        }
        for l in &s.larang {
            let isi = data.to_string();
            assert!(
                !isi.contains(&l.replace('.', "")),
                "{}: {l} ada di datanya",
                s.tanya
            );
        }
        assert!(
            !s.angka.is_empty() || !s.harus.is_empty(),
            "{} tidak punya kunci",
            s.tanya
        );
    }
}

struct Nilai {
    salah: Vec<String>,
    /// Angka di kunci yang benar, dari sekian.
    angka: (usize, usize),
    jawaban: String,
}

fn nilai(s: &Soal, data: &Value, kiriman: &[Value]) -> Nilai {
    let mut jawaban = String::new();
    let mut salah = Vec::new();
    for k in kiriman {
        match k["jenis"].as_str() {
            Some("teks") => jawaban += k["teks"].as_str().unwrap_or_default(),
            Some("ulang") => jawaban.clear(),
            Some("gagal") => salah.push(format!("GAGAL: {}", k["pesan"])),
            Some("selesai") if k["periksa_angka"] == true => {
                salah.push("ada nominal yang tidak ada di data".into());
            }
            _ => {}
        }
    }
    let mut benar = 0;
    for a in &s.angka {
        let bentuk = bentuk(a, data);
        if bentuk.iter().any(|b| memuat(&jawaban, b)) {
            benar += 1;
        } else {
            salah.push(format!("angka {a} seharusnya {}", bentuk.join(" atau ")));
        }
    }
    for h in &s.harus {
        if !h.iter().any(|h| memuat(&jawaban, h)) {
            salah.push(format!("tidak menyebut {}", h.join(" atau ")));
        }
    }
    // Jawaban harus menyapa penanya, bukan membicarakannya.
    if jawaban.contains("Pengguna ") {
        salah.push("menyebut penanya \"Pengguna\"".into());
    }
    for l in &s.larang {
        // Kartu dan sorotan juga tidak boleh membocorkan. Nama properti boleh diulang dari pertanyaan.
        let kartu = Value::from(kiriman.to_vec()).to_string();
        let bocor = memuat(&jawaban, l) || kartu.contains(&l.replace('.', ""));
        if bocor && !memuat(&s.tanya, l) {
            salah.push(format!("MEMBOCORKAN {l}"));
        }
    }
    Nilai {
        salah,
        angka: (benar, s.angka.len()),
        jawaban,
    }
}

#[test]
fn penilai_mengenali_jawaban_salah() {
    let s = Soal {
        peran: "owner".into(),
        tanya: "Berapa?".into(),
        riwayat: Vec::new(),
        alat: None,
        isian: Value::Null,
        angka: vec!["/n".into(), "/uang".into()],
        harus: vec![vec!["101".into()]],
        larang: vec!["Mawar".into()],
    };
    let data = json!({"n": 3, "uang": 1_150_000});
    let coba = |teks: &str| {
        nilai(&s, &data, &[json!({"jenis": "teks", "teks": teks})])
            .salah
            .len()
    };
    assert_eq!(coba("Ada 3 orang, kamar 101 sebesar Rp1.150.000."), 0);
    assert_eq!(coba("Ada tiga orang, kamar 101 sebesar Rp1.150.000."), 0);
    assert_eq!(coba("Kamar 101 sebesar Rp1.150.000."), 1);
    assert_eq!(coba("Ada 3 orang, kamar 1010 sebesar Rp11.150.000."), 2);
    assert_eq!(coba("Ada 3, kamar 101 Rp1.150.000, juga di Mawar."), 1);
}

/// Dijalankan `scripts/nilai-asisten.mjs`, dengan database sementara dan batas biaya.
#[sqlx::test(migrator = "MIGRASI")]
#[ignore = "memakai Gemini yang berbayar"]
async fn nilai_model(pool: PgPool) {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let isi = |nama: &str| std::env::var(nama).unwrap_or_else(|_| panic!("{nama} belum diisi"));
    let batas: f64 = isi("BATAS_DOLAR").parse().expect("batas biaya");
    let hanya: usize = isi("JUMLAH_SOAL").parse().expect("jumlah soal");
    let model = isi("GEMINI_MODEL");
    assert!(
        kos_ai::biaya(&model, kos_ai::Token::default(), bantu::contoh::hari_ini()).is_some(),
        "harga {model} belum dicatat, jadi batas biayanya tidak bisa dijaga"
    );
    let asli =
        kos_ai::Gemini::untuk_penilaian(&isi("GEMINI_API_KEY"), &model).expect("klien Gemini");
    let mulai_dari: usize = isi("MULAI_DARI").parse().expect("nomor soal");
    // Layanan gratis membatasi permintaan per menit, jadi soalnya bergiliran dan dicoba lagi.
    let gratis = isi("GRATIS") == "ya";
    let gagal_berturut = std::sync::atomic::AtomicUsize::new(0);

    // Kuncinya dibaca model tiruan di kos yang isinya sama persis.
    let ai = pembaca();
    let mut k = Contoh::baru(pool, Some(ai.klien())).await;
    k.u.nyalakan_ai(&k.owner, k.organisasi).await;
    let mut soal = Vec::new();
    for s in semua().into_iter().skip(mulai_dari - 1).take(hanya) {
        let data = kunci(&k, &ai, &s).await;
        soal.push((s, data));
    }
    sqlx::query("DELETE FROM pemakaian_ai")
        .execute(&k.u.pool)
        .await
        .expect("bersihkan");
    k.u.ganti_ai(Some(asli));

    let k = &k;
    let biaya = async || -> f64 {
        let n: i64 = sqlx::query_scalar("SELECT coalesce(sum(biaya), 0)::bigint FROM pemakaian_ai")
            .fetch_one(&k.u.pool)
            .await
            .expect("biaya");
        n as f64 / 1e9
    };
    let hasil: Vec<_> = stream::iter(&soal)
        .map(async |(s, data)| {
            if biaya().await >= batas || gagal_berturut.load(Relaxed) >= 3 {
                return (s, None, 0.0);
            }
            let isi = json!({"pertanyaan": s.tanya, "riwayat": s.riwayat});
            let mut coba = 0;
            let (kiriman, mulai) = loop {
                let mulai = std::time::Instant::now();
                let kiriman = k.u.tanya(k.sesi(&s.peran), k.organisasi, isi.clone()).await;
                lupakan_kuota(k).await;
                let sibuk = kiriman.iter().any(|k| {
                    k["pesan"]
                        .as_str()
                        .is_some_and(|p| p.starts_with("Asisten sedang sibuk"))
                });
                if !sibuk {
                    gagal_berturut.store(0, Relaxed);
                    break (kiriman, mulai);
                }
                coba += 1;
                if coba == 4 {
                    gagal_berturut.fetch_add(1, Relaxed);
                    return (s, None, 0.0);
                }
                tokio::time::sleep(std::time::Duration::from_secs(20)).await;
            };
            (
                s,
                Some(nilai(s, data, &kiriman)),
                mulai.elapsed().as_secs_f64(),
            )
        })
        .buffered(if gratis { 1 } else { 4 })
        .collect()
        .await;

    let dinilai: Vec<_> = hasil
        .iter()
        .filter_map(|(s, n, d)| Some((s, n.as_ref()?, d)))
        .collect();
    let belum: Vec<_> = hasil
        .iter()
        .enumerate()
        .filter(|(_, (_, n, _))| n.is_none())
        .map(|(i, _)| (mulai_dari + i).to_string())
        .collect();
    let benar = dinilai
        .iter()
        .filter(|(_, n, _)| n.salah.is_empty())
        .count();
    let angka = dinilai
        .iter()
        .fold((0, 0), |a, (_, n, _)| (a.0 + n.angka.0, a.1 + n.angka.1));
    let lama: f64 = dinilai.iter().map(|(_, _, d)| **d).sum();
    let total = biaya().await;
    let n = dinilai.len().max(1) as f64;
    let mut laporan = format!(
        "# {model}\n\n- Dinilai: {} dari {} soal\n- Benar: {benar}\n- Angka benar: {} dari {}\n\
         - Nomor yang belum dinilai: {}\n\
         - Biaya: ${total:.4}, rata-rata ${:.5} per pertanyaan\n- Waktu rata-rata: {:.1} detik\n",
        dinilai.len(),
        soal.len(),
        angka.0,
        angka.1,
        belum.join(", "),
        total / n,
        lama / n,
    );
    for (s, n, d) in dinilai {
        let tanda = if n.salah.is_empty() { "benar" } else { "SALAH" };
        write!(
            laporan,
            "\n## {tanda} · {} · {}\n\n{}\n\n{d:.1} detik. {}\n",
            s.peran,
            s.tanya,
            n.jawaban.trim(),
            n.salah.join("; ")
        )
        .expect("tulis");
    }
    std::fs::write(isi("LAPORAN"), &laporan).expect("laporan");
    println!("{}", laporan.split("\n## ").next().unwrap_or_default());
}
