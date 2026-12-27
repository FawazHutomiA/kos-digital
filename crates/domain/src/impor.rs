//! Membaca isi sel dari file CSV dan Excel milik pelanggan.
//!
//! Penulisannya beragam, jadi bentuk yang lazim di Indonesia diterima. Yang bisa
//! berarti dua hal ditolak, bukan ditebak.

use jiff::{ToSpan, civil::Date};

/// Isi satu sel. CSV hanya punya teks.
#[derive(Debug, Clone, PartialEq)]
pub enum Sel {
    Teks(String),
    Angka(f64),
    Tanggal(Date),
}

impl Sel {
    /// Isi seperti yang terlihat di lembar kerja, tanpa spasi di tepinya.
    pub fn teks(&self) -> String {
        match self {
            Self::Teks(t) => t.trim().to_owned(),
            Self::Angka(a) => a.to_string(),
            Self::Tanggal(t) => t.strftime("%d/%m/%Y").to_string(),
        }
    }

    pub fn kosong(&self) -> bool {
        matches!(self, Self::Teks(t) if t.trim().is_empty())
    }
}

/// Bilangan bulat dari sel angka. Pecahan ditolak.
fn bulat(a: f64) -> Option<i64> {
    // Di atas batas ini `f64` tidak lagi tepat.
    (a.fract() == 0.0 && a.abs() < 9e15).then_some(a as i64)
}

/// Rupiah: `1500000`, `1.500.000`, `1,500,000`, `Rp 1.500.000,00`.
pub fn baca_rupiah(sel: &Sel) -> Option<i64> {
    let teks = match sel {
        Sel::Angka(a) => return bulat(*a),
        Sel::Tanggal(_) => return None,
        Sel::Teks(t) => t.trim(),
    };
    let teks = match teks.get(..2) {
        Some(awal) if awal.eq_ignore_ascii_case("rp") => {
            teks[2..].trim_start_matches('.').trim_start()
        }
        _ => teks,
    };
    // Sen selalu nol di sini. Isi lain berarti salah tulis.
    let teks = [",00", ".00", ",-"]
        .iter()
        .find_map(|akhir| {
            teks.strip_suffix(akhir)
                .filter(|t| !t.contains(&akhir[..1]))
        })
        .unwrap_or(teks);
    let pemisah = teks.chars().find(|h| !h.is_ascii_digit());
    let angka = match pemisah {
        None => teks.to_owned(),
        Some(p @ ('.' | ',' | ' ')) => {
            let mut bagian = teks.split(p);
            let depan = bagian.next()?;
            let sisa: Vec<&str> = bagian.collect();
            if !(1..=3).contains(&depan.len()) || sisa.iter().any(|b| b.len() != 3) {
                return None;
            }
            depan.to_owned() + &sisa.concat()
        }
        Some(_) => return None,
    };
    if angka.is_empty() || !angka.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    angka.parse().ok()
}

/// Bilangan kecil seperti lantai dan tanggal jatuh tempo.
pub fn baca_bulat(sel: &Sel) -> Option<i16> {
    match sel {
        Sel::Angka(a) => bulat(*a).and_then(|a| a.try_into().ok()),
        Sel::Teks(t) => t.trim().parse().ok(),
        Sel::Tanggal(_) => None,
    }
}

/// Periode bayar dalam bulan: `3`, `3 bulan`, `bulanan`, atau `tahunan`.
pub fn baca_periode(sel: &Sel) -> Option<i16> {
    let teks = sel.teks().to_lowercase();
    match teks.as_str() {
        "bulanan" | "per bulan" | "setiap bulan" => return Some(1),
        "tahunan" | "per tahun" | "setiap tahun" | "1 tahun" => return Some(12),
        _ => {}
    }
    teks.strip_suffix("bulan")
        .unwrap_or(&teks)
        .trim()
        .parse()
        .ok()
}

/// Nomor HP. Lembar kerja membuang angka nol di depan, jadi nol itu dikembalikan.
pub fn baca_hp(sel: &Sel) -> String {
    let teks = sel.teks();
    if teks.starts_with('8') {
        format!("0{teks}")
    } else {
        teks
    }
}

const BULAN: [&[&str]; 12] = [
    &["jan", "januari", "january"],
    &["feb", "februari", "february"],
    &["mar", "maret", "march"],
    &["apr", "april"],
    &["mei", "may"],
    &["jun", "juni", "june"],
    &["jul", "juli", "july"],
    &["agu", "ags", "agt", "agustus", "aug", "august"],
    &["sep", "sept", "september"],
    &["okt", "oktober", "oct", "october"],
    &["nov", "november"],
    &["des", "desember", "dec", "december"],
];

/// Tanggal: `31/01/2026`, `31-1-2026`, `31 Januari 2026`, `2026-01-31`, atau
/// sel tanggal Excel. Urutannya selalu hari lebih dulu, kecuali tahunnya di depan.
pub fn baca_tanggal(sel: &Sel) -> Option<Date> {
    let teks = match sel {
        Sel::Tanggal(t) => return Some(*t),
        Sel::Angka(a) => return tanggal_excel(*a),
        Sel::Teks(t) => t.trim().to_lowercase(),
    };
    let bagian: Vec<&str> = teks
        .split(['/', '-', '.', ' '])
        .filter(|b| !b.is_empty())
        .collect();
    let [a, b, c] = bagian[..] else { return None };
    let bulan = BULAN
        .iter()
        .position(|nama| nama.contains(&b))
        .and_then(|i| i8::try_from(i + 1).ok())
        .or_else(|| b.parse().ok())?;
    let (hari, tahun) = if a.len() == 4 { (c, a) } else { (a, c) };
    let tahun: i16 = match tahun.len() {
        4 => tahun.parse().ok()?,
        2 => 2000 + tahun.parse::<i16>().ok()?,
        _ => return None,
    };
    Date::new(tahun, bulan, hari.parse().ok()?).ok()
}

/// Excel menghitung hari sejak 30 Desember 1899. Hanya tahun 1990 sampai 2100
/// yang diterima, supaya angka biasa tidak dianggap tanggal.
pub fn tanggal_excel(a: f64) -> Option<Date> {
    let hari = a.trunc();
    if !(32_874.0..=73_415.0).contains(&hari) {
        return None;
    }
    Date::constant(1899, 12, 30)
        .checked_add((hari as i64).days())
        .ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn t(teks: &str) -> Sel {
        Sel::Teks(teks.to_owned())
    }

    #[test]
    fn rupiah_dibaca_dari_penulisan_yang_lazim() {
        for teks in [
            "1500000",
            "1.500.000",
            "1,500,000",
            "1 500 000",
            "Rp1.500.000",
            "Rp. 1.500.000,00",
            "rp 1500000",
            " 1.500.000,- ",
        ] {
            assert_eq!(baca_rupiah(&t(teks)), Some(1_500_000), "{teks}");
        }
        assert_eq!(baca_rupiah(&Sel::Angka(1_500_000.0)), Some(1_500_000));
        assert_eq!(baca_rupiah(&t("0")), Some(0));
        for teks in [
            "",
            "Rp",
            "1.5",
            "1,5 juta",
            "1.500.00",
            "1.500,000",
            "-5",
            "1500rb",
            "é1",
            "1.500.000,50",
        ] {
            assert_eq!(baca_rupiah(&t(teks)), None, "{teks}");
        }
        assert_eq!(baca_rupiah(&Sel::Angka(1500.5)), None);
    }

    #[test]
    fn tanggal_dibaca_dengan_hari_lebih_dulu() {
        let jawab = Some(date(2026, 1, 31));
        for teks in [
            "31/01/2026",
            "31/1/26",
            "31-01-2026",
            "31.1.2026",
            "31 Januari 2026",
            "31-Jan-26",
            "2026-01-31",
        ] {
            assert_eq!(baca_tanggal(&t(teks)), jawab, "{teks}");
        }
        assert_eq!(baca_tanggal(&Sel::Angka(46_053.0)), jawab);
        assert_eq!(baca_tanggal(&t("5/6/2026")), Some(date(2026, 6, 5)));
        for teks in [
            "",
            "01/31/2026",
            "31/02/2026",
            "Januari 2026",
            "31/01",
            "1/1/026",
        ] {
            assert_eq!(baca_tanggal(&t(teks)), None, "{teks}");
        }
        assert_eq!(baca_tanggal(&Sel::Angka(101.0)), None);
    }

    #[test]
    fn nol_di_depan_nomor_hp_dikembalikan() {
        assert_eq!(baca_hp(&Sel::Angka(81_234_567_890.0)), "081234567890");
        assert_eq!(baca_hp(&t("0812 3456 7890")), "0812 3456 7890");
        assert_eq!(baca_hp(&Sel::Angka(6_281_234_567_890.0)), "6281234567890");
    }

    #[test]
    fn periode_dan_bilangan_kecil() {
        for (teks, bulan) in [
            ("1", Some(1)),
            ("3 bulan", Some(3)),
            ("Bulanan", Some(1)),
            ("tahunan", Some(12)),
            ("sering", None),
        ] {
            assert_eq!(baca_periode(&t(teks)), bulan, "{teks}");
        }
        assert_eq!(baca_periode(&Sel::Angka(6.0)), Some(6));
        assert_eq!(baca_bulat(&Sel::Angka(2.0)), Some(2));
        assert_eq!(baca_bulat(&Sel::Angka(2.5)), None);
        assert_eq!(baca_bulat(&t(" 31 ")), Some(31));
    }
}
