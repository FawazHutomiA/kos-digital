//! Keluhan, servis, dan saran mengganti barang.

use jiff::civil::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKeluhan {
    Baru,
    Dikerjakan,
    /// Pengelola menganggap beres, pelapor belum memastikan.
    MenungguKonfirmasi,
    Selesai,
}

impl StatusKeluhan {
    pub const SEMUA: [Self; 4] = [
        Self::Baru,
        Self::Dikerjakan,
        Self::MenungguKonfirmasi,
        Self::Selesai,
    ];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Baru => "baru",
            Self::Dikerjakan => "dikerjakan",
            Self::MenungguKonfirmasi => "menunggu_konfirmasi",
            Self::Selesai => "selesai",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|s| s.teks() == teks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Langkah {
    Kerjakan,
    /// Pekerjaannya beres menurut pengelola.
    Selesaikan,
    /// Dipastikan beres.
    Tutup,
    BukaLagi,
}

/// Hubungan pelaku dengan satu keluhan. Pengelola bisa sekaligus pelapornya.
#[derive(Debug, Clone, Copy)]
pub struct Pelaku {
    pub pengelola: bool,
    pub pelapor: bool,
}

/// Pelapor yang tidak menjawab selama ini dianggap setuju, dan pengelola boleh menutup.
pub const HARI_KONFIRMASI: i32 = 3;

/// Status berikutnya, atau kosong bila langkahnya tidak boleh diambil.
///
/// `hari` adalah lama keluhan berada di status sekarang.
pub fn langkah(
    status: StatusKeluhan,
    pelaku: Pelaku,
    langkah: Langkah,
    hari: i32,
) -> Option<StatusKeluhan> {
    use StatusKeluhan as S;
    let Pelaku { pengelola, pelapor } = pelaku;
    match (langkah, status) {
        (Langkah::Kerjakan, S::Baru) if pengelola => Some(S::Dikerjakan),
        // Laporan pengelola sendiri tidak perlu dikonfirmasi siapa pun.
        (Langkah::Selesaikan, S::Baru | S::Dikerjakan) if pengelola => Some(if pelapor {
            S::Selesai
        } else {
            S::MenungguKonfirmasi
        }),
        (Langkah::Tutup, S::Baru | S::Dikerjakan | S::MenungguKonfirmasi) if pelapor => {
            Some(S::Selesai)
        }
        (Langkah::Tutup, S::MenungguKonfirmasi) if pengelola && hari >= HARI_KONFIRMASI => {
            Some(S::Selesai)
        }
        (Langkah::BukaLagi, S::MenungguKonfirmasi | S::Selesai) if pengelola || pelapor => {
            Some(S::Baru)
        }
        _ => None,
    }
}

/// Servis dalam setahun terakhir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Setahun {
    pub kali: usize,
    pub biaya: i64,
}

pub fn setahun(servis: impl IntoIterator<Item = (Date, i64)>, hari_ini: Date) -> Setahun {
    servis
        .into_iter()
        .filter(|(tanggal, _)| (hari_ini - *tanggal).get_days() <= 365)
        .fold(Setahun::default(), |s, (_, biaya)| Setahun {
            kali: s.kali + 1,
            biaya: s.biaya.saturating_add(biaya),
        })
}

/// Servis sudah 3 kali dan biayanya lebih dari 35% harga barang baru.
pub fn saran_ganti(s: Setahun, harga_baru: i64) -> bool {
    harga_baru > 0 && s.kali >= 3 && i128::from(s.biaya) * 100 > i128::from(harga_baru) * 35
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const PENGHUNI: Pelaku = Pelaku {
        pengelola: false,
        pelapor: true,
    };
    const PENJAGA: Pelaku = Pelaku {
        pengelola: true,
        pelapor: false,
    };

    #[test]
    fn dari_laporan_sampai_konfirmasi_lalu_dibuka_lagi() {
        use StatusKeluhan as S;
        let mut s = S::Baru;
        for (siapa, l, hasil) in [
            (PENJAGA, Langkah::Kerjakan, S::Dikerjakan),
            (PENJAGA, Langkah::Selesaikan, S::MenungguKonfirmasi),
            (PENGHUNI, Langkah::BukaLagi, S::Baru),
            (PENJAGA, Langkah::Selesaikan, S::MenungguKonfirmasi),
            (PENGHUNI, Langkah::Tutup, S::Selesai),
            (PENGHUNI, Langkah::BukaLagi, S::Baru),
        ] {
            s = langkah(s, siapa, l, 0).expect("langkah sah");
            assert_eq!(s, hasil);
        }
    }

    #[test]
    fn penghuni_tidak_mengerjakan_dan_penjaga_menunggu_jawaban() {
        use StatusKeluhan as S;
        for l in [Langkah::Kerjakan, Langkah::Selesaikan] {
            assert_eq!(langkah(S::Baru, PENGHUNI, l, 9), None);
        }
        let tutup = |hari| langkah(S::MenungguKonfirmasi, PENJAGA, Langkah::Tutup, hari);
        assert_eq!(tutup(2), None);
        assert_eq!(tutup(3), Some(S::Selesai));
        assert_eq!(langkah(S::Baru, PENJAGA, Langkah::Tutup, 9), None);
        assert_eq!(langkah(S::Selesai, PENGHUNI, Langkah::Tutup, 0), None);
    }

    #[test]
    fn laporan_pengelola_sendiri_langsung_selesai() {
        let sendiri = Pelaku {
            pengelola: true,
            pelapor: true,
        };
        assert_eq!(
            langkah(StatusKeluhan::Baru, sendiri, Langkah::Selesaikan, 0),
            Some(StatusKeluhan::Selesai)
        );
    }

    #[test]
    fn hanya_setahun_terakhir_yang_dihitung() {
        let hari_ini = date(2026, 12, 26);
        let servis = [
            (date(2025, 12, 25), 1),
            (date(2025, 12, 26), 10),
            (hari_ini, 100),
        ];
        assert_eq!(
            setahun(servis, hari_ini),
            Setahun {
                kali: 2,
                biaya: 110
            }
        );
    }

    #[test]
    fn saran_ganti_tepat_di_batasnya() {
        let s = |kali, biaya| saran_ganti(Setahun { kali, biaya }, 4_000_000);
        assert!(!s(3, 1_400_000), "tepat 35% belum");
        assert!(s(3, 1_400_001));
        assert!(!s(2, 4_000_000), "dua kali belum");
        assert!(!saran_ganti(
            Setahun {
                kali: 9,
                biaya: 9_000_000
            },
            0
        ));
    }
}
