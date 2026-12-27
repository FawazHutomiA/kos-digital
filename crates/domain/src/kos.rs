//! Aturan bangunan: lantai, ukuran, nomor kamar, dan jenis barang.

use std::ops::RangeInclusive;

use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    tz::Offset,
};

pub const LANTAI: RangeInclusive<i16> = 1..=6;
/// Nol dipakai bila kamarnya akan diimpor dari file.
pub const KAMAR_PER_LANTAI: RangeInclusive<i16> = 0..=30;
pub const KAMAR_PER_PROPERTI: usize = 100;
pub const LEBAR_CM: RangeInclusive<i32> = 240..=600;
pub const PANJANG_CM: RangeInclusive<i32> = 240..=700;
pub const HARGA: RangeInclusive<i64> = 0..=1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    Wib,
    Wita,
    Wit,
}

impl Zona {
    pub const SEMUA: [Self; 3] = [Self::Wib, Self::Wita, Self::Wit];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Wib => "wib",
            Self::Wita => "wita",
            Self::Wit => "wit",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|z| z.teks() == teks)
    }

    /// Tanggal di lokasi kos. Indonesia tidak mengenal jam musim panas.
    pub fn tanggal(self, waktu: Timestamp) -> Date {
        self.setempat(waktu).date()
    }

    /// Jam di lokasi kos, 0 sampai 23.
    pub fn jam(self, waktu: Timestamp) -> i16 {
        self.setempat(waktu).hour().into()
    }

    fn setempat(self, waktu: Timestamp) -> DateTime {
        let jam = match self {
            Self::Wib => 7,
            Self::Wita => 8,
            Self::Wit => 9,
        };
        Offset::constant(jam).to_datetime(waktu)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JenisBarang {
    Ac,
    Kipas,
    Kasur,
    Lemari,
    Meja,
    KamarMandi,
    Lampu,
}

impl JenisBarang {
    pub const SEMUA: [Self; 7] = [
        Self::Ac,
        Self::Kipas,
        Self::Kasur,
        Self::Lemari,
        Self::Meja,
        Self::KamarMandi,
        Self::Lampu,
    ];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Ac => "ac",
            Self::Kipas => "kipas",
            Self::Kasur => "kasur",
            Self::Lemari => "lemari",
            Self::Meja => "meja",
            Self::KamarMandi => "kamar_mandi",
            Self::Lampu => "lampu",
        }
    }

    pub fn nama(self) -> &'static str {
        match self {
            Self::Ac => "AC",
            Self::Kipas => "Kipas angin",
            Self::Kasur => "Kasur",
            Self::Lemari => "Lemari",
            Self::Meja => "Meja",
            Self::KamarMandi => "Kamar mandi",
            Self::Lampu => "Lampu",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|j| j.teks() == teks)
    }
}

/// Nomor kamar: 1–10 huruf, angka, atau tanda hubung.
pub fn baca_nomor(teks: &str) -> Option<String> {
    let nomor = teks.trim();
    let sah = (1..=10).contains(&nomor.len())
        && nomor
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    sah.then(|| nomor.to_owned())
}

/// Nomor yang muncul lebih dari sekali. 1a dan 1A dianggap sama.
pub fn nomor_ganda(nomor: &[String]) -> Option<&str> {
    nomor
        .iter()
        .enumerate()
        .find(|(i, n)| nomor[..*i].iter().any(|m| m.eq_ignore_ascii_case(n)))
        .map(|(_, n)| n.as_str())
}

/// Lantai dan nomor semua kamar untuk panduan awal: 101, 102, …, 201, …
pub fn susun_kamar(lantai: i16, per_lantai: i16) -> Vec<(i16, String)> {
    (1..=lantai)
        .flat_map(|l| {
            (1..=per_lantai).map(move |k| (l, (i32::from(l) * 100 + i32::from(k)).to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanggal_mengikuti_lokasi_kos() {
        // Pukul 23.30 di Jakarta sudah lewat tengah malam di Makassar dan Jayapura.
        let waktu: Timestamp = "2026-12-31T16:30:00Z".parse().expect("waktu sah");
        assert_eq!(Zona::Wib.tanggal(waktu).to_string(), "2026-12-31");
        assert_eq!(Zona::Wita.tanggal(waktu).to_string(), "2027-01-01");
        assert_eq!(Zona::Wit.tanggal(waktu).to_string(), "2027-01-01");
    }

    #[test]
    fn teks_bolak_balik() {
        for z in Zona::SEMUA {
            assert_eq!(Zona::dari_teks(z.teks()), Some(z));
        }
        for j in JenisBarang::SEMUA {
            assert_eq!(JenisBarang::dari_teks(j.teks()), Some(j));
        }
        assert_eq!(JenisBarang::dari_teks("kulkas"), None);
    }

    #[test]
    fn nomor_dirapikan_dan_diperiksa() {
        assert_eq!(baca_nomor(" A-101 "), Some("A-101".into()));
        for salah in ["", " ", "12 3", "101/2", "12345678901", "１"] {
            assert_eq!(baca_nomor(salah), None, "{salah}");
        }
    }

    #[test]
    fn nomor_ganda_tanpa_membedakan_huruf_besar() {
        let n = |daftar: &[&str]| daftar.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        assert_eq!(nomor_ganda(&n(&["1a", "2", "1A"])), Some("1A"));
        assert_eq!(nomor_ganda(&n(&["101", "102"])), None);
    }

    #[test]
    fn panduan_awal_menomori_per_lantai() {
        let kamar = susun_kamar(3, 4);
        assert_eq!(kamar.len(), 12);
        assert_eq!(kamar[0], (1, "101".into()));
        assert_eq!(kamar[11], (3, "304".into()));
        assert_eq!(susun_kamar(1, 12)[11].1, "112");
    }
}
