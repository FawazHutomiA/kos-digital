//! Paket, harga, batas pemakaian, dan masa berlaku langganan.

use jiff::{ToSpan, civil::Date};

/// Setelah masa berlakunya habis, kos masih berjalan penuh selama ini.
pub const TENGGANG_HARI: i32 = 7;
/// Kuota asisten paling banyak selama masa coba, karena biayanya kita tanggung.
pub const AI_MASA_COBA: i64 = 100;
pub const PILIHAN_BULAN: [i16; 4] = [1, 3, 6, 12];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Paket {
    Gratis,
    Dasar,
    Pro,
}

/// Seberapa lengkap halaman Laporan. Ekspor data selalu lengkap di semua paket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Laporan {
    Tidak,
    Ringkas,
    Lengkap,
}

impl Paket {
    pub const SEMUA: [Self; 3] = [Self::Gratis, Self::Dasar, Self::Pro];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Gratis => "gratis",
            Self::Dasar => "dasar",
            Self::Pro => "pro",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|p| p.teks() == teks)
    }

    pub fn nama(self) -> &'static str {
        match self {
            Self::Gratis => "Gratis",
            Self::Dasar => "Dasar",
            Self::Pro => "Pro",
        }
    }

    /// Rupiah per kamar per bulan.
    pub fn harga_kamar(self) -> i64 {
        match self {
            Self::Gratis => 0,
            Self::Dasar => 6_000,
            Self::Pro => 10_000,
        }
    }

    /// Paling sedikit per bulan.
    pub fn harga_minimum(self) -> i64 {
        match self {
            Self::Gratis => 0,
            Self::Dasar => 60_000,
            Self::Pro => 150_000,
        }
    }

    pub fn harga(self, kamar: i64, bulan: i16) -> i64 {
        (kamar * self.harga_kamar()).max(self.harga_minimum()) * i64::from(bulan)
    }

    /// Kosong berarti tanpa batas.
    pub fn batas_kamar(self) -> Option<i64> {
        (self == Self::Gratis).then_some(5)
    }

    /// Kosong berarti tanpa batas.
    pub fn batas_penjaga(self) -> Option<i64> {
        match self {
            Self::Gratis => Some(0),
            Self::Dasar => Some(1),
            Self::Pro => None,
        }
    }

    pub fn laporan(self) -> Laporan {
        match self {
            Self::Gratis => Laporan::Tidak,
            Self::Dasar => Laporan::Ringkas,
            Self::Pro => Laporan::Lengkap,
        }
    }

    /// Pertanyaan AI per bulan. Kamar yang sudah tercakup harga minimum ikut
    /// dihitung, supaya kos kecil yang membayar tidak mendapat lebih sedikit
    /// daripada paket Gratis.
    pub fn kuota_ai(self, kamar: i64) -> i64 {
        let per_kamar = match self {
            Self::Gratis => return 10,
            Self::Dasar => 1,
            Self::Pro => 5,
        };
        per_kamar * kamar.max(self.harga_minimum() / self.harga_kamar())
    }

    /// Apakah pemakaian sekarang masih di dalam batas paket ini.
    pub fn muat(self, kamar: i64, penjaga: i64) -> bool {
        self.batas_kamar().is_none_or(|b| kamar <= b)
            && self.batas_penjaga().is_none_or(|b| penjaga <= b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keadaan {
    Aktif,
    /// Masa berlakunya sudah habis, tetapi kosnya belum dikunci.
    Tenggang,
    /// Data hanya bisa dibaca dan diekspor.
    Berakhir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Langganan {
    pub paket: Paket,
    pub coba: bool,
    /// Hari terakhir yang dibayar atau dicoba. Kosong untuk paket Gratis.
    pub sampai: Option<Date>,
}

impl Langganan {
    /// Hari terakhir sebelum kosnya menjadi hanya-baca.
    pub fn terkunci_setelah(&self) -> Option<Date> {
        self.sampai.map(|s| s.saturating_add(TENGGANG_HARI.days()))
    }

    pub fn keadaan(&self, hari_ini: Date) -> Keadaan {
        match (self.sampai, self.terkunci_setelah()) {
            (Some(s), Some(k)) if hari_ini > s => {
                if hari_ini > k {
                    Keadaan::Berakhir
                } else {
                    Keadaan::Tenggang
                }
            }
            _ => Keadaan::Aktif,
        }
    }

    pub fn kuota_ai(&self, kamar: i64) -> i64 {
        let kuota = self.paket.kuota_ai(kamar);
        if self.coba {
            kuota.min(AI_MASA_COBA)
        } else {
            kuota
        }
    }

    /// Paket berbayar yang masih berjalan tidak bisa diganti dengan yang lebih murah.
    pub fn boleh_pilih(&self, paket: Paket, hari_ini: Date) -> bool {
        self.coba || paket >= self.paket || self.sampai.is_none_or(|s| hari_ini > s)
    }

    /// Masa yang dibeli, dari hari pertama sampai hari terakhirnya.
    ///
    /// Sisa hari tidak pernah hangus. Naik paket mulai hari ini juga, karena
    /// sisa paket lamanya sudah dipotong dari harganya.
    pub fn masa_baru(&self, paket: Paket, bulan: i16, hari_ini: Date) -> (Date, Date) {
        let menyambung = self.coba || paket == self.paket;
        let dari = match self.sampai {
            Some(s) if menyambung && self.keadaan(hari_ini) != Keadaan::Berakhir => {
                s.saturating_add(1.day())
            }
            _ => hari_ini,
        };
        // Bulan yang lebih pendek memakai hari terakhirnya.
        let akhir = dari.saturating_add(bulan.months()).saturating_sub(1.day());
        (dari, akhir)
    }
}

/// Nilai hari yang belum terpakai dari satu pembayaran, dibulatkan ke bawah.
pub fn sisa_nilai(nilai: i64, dari: Date, sampai: Date, hari_ini: Date) -> i64 {
    let hari = |a: Date, b: Date| i64::from((b - a).get_days()) + 1;
    let semua = hari(dari, sampai);
    let sisa = hari(hari_ini.max(dari), sampai).clamp(0, semua);
    nilai * sisa / semua
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn harga_mengikuti_kamar_dengan_batas_terendah() {
        assert_eq!(Paket::Dasar.harga(3, 1), 60_000);
        assert_eq!(Paket::Dasar.harga(10, 1), 60_000);
        assert_eq!(Paket::Dasar.harga(11, 3), 198_000);
        assert_eq!(Paket::Pro.harga(15, 1), 150_000);
        assert_eq!(Paket::Pro.harga(40, 12), 4_800_000);
        assert_eq!(Paket::Gratis.harga(5, 12), 0);
    }

    #[test]
    fn paket_berbayar_tidak_pernah_mendapat_kuota_di_bawah_gratis() {
        for kamar in 0..200 {
            assert!(Paket::Dasar.kuota_ai(kamar) >= Paket::Gratis.kuota_ai(kamar));
            assert!(Paket::Pro.kuota_ai(kamar) >= Paket::Dasar.kuota_ai(kamar));
        }
        assert_eq!(Paket::Dasar.kuota_ai(40), 40);
        assert_eq!(Paket::Pro.kuota_ai(40), 200);
    }

    fn sampai(paket: Paket, coba: bool, s: Date) -> Langganan {
        Langganan {
            paket,
            coba,
            sampai: Some(s),
        }
    }

    #[test]
    fn terkunci_setelah_masa_tenggang() {
        let l = sampai(Paket::Dasar, false, date(2027, 1, 31));
        assert_eq!(l.keadaan(date(2027, 1, 31)), Keadaan::Aktif);
        assert_eq!(l.keadaan(date(2027, 2, 1)), Keadaan::Tenggang);
        assert_eq!(l.keadaan(date(2027, 2, 7)), Keadaan::Tenggang);
        assert_eq!(l.keadaan(date(2027, 2, 8)), Keadaan::Berakhir);
        let gratis = Langganan {
            paket: Paket::Gratis,
            coba: false,
            sampai: None,
        };
        assert_eq!(gratis.keadaan(date(2099, 1, 1)), Keadaan::Aktif);
    }

    #[test]
    fn perpanjangan_menyambung_dan_tidak_menghanguskan_hari() {
        let hari_ini = date(2027, 1, 20);
        let coba = sampai(Paket::Pro, true, date(2027, 1, 31));
        assert_eq!(
            coba.masa_baru(Paket::Dasar, 1, hari_ini),
            (date(2027, 2, 1), date(2027, 2, 28))
        );
        let tenggang = sampai(Paket::Dasar, false, date(2027, 1, 15));
        assert_eq!(
            tenggang.masa_baru(Paket::Dasar, 3, hari_ini),
            (date(2027, 1, 16), date(2027, 4, 15))
        );
        // Yang sudah lama berhenti mulai lagi dari hari ini.
        let lama = sampai(Paket::Dasar, false, date(2026, 6, 1));
        assert_eq!(
            lama.masa_baru(Paket::Dasar, 1, hari_ini),
            (hari_ini, date(2027, 2, 19))
        );
        let naik = sampai(Paket::Dasar, false, date(2027, 6, 1));
        assert_eq!(naik.masa_baru(Paket::Pro, 1, hari_ini).0, hari_ini);
    }

    #[test]
    fn paket_lebih_murah_menunggu_masa_berlaku_habis() {
        let pro = sampai(Paket::Pro, false, date(2027, 1, 31));
        assert!(!pro.boleh_pilih(Paket::Dasar, date(2027, 1, 31)));
        assert!(pro.boleh_pilih(Paket::Pro, date(2027, 1, 31)));
        assert!(pro.boleh_pilih(Paket::Gratis, date(2027, 2, 1)));
        assert!(
            sampai(Paket::Pro, true, date(2027, 1, 31))
                .boleh_pilih(Paket::Gratis, date(2027, 1, 1))
        );
    }

    #[test]
    fn sisa_nilai_dihitung_per_hari() {
        let (dari, akhir) = (date(2027, 1, 1), date(2027, 1, 30));
        assert_eq!(sisa_nilai(60_000, dari, akhir, date(2027, 1, 16)), 30_000);
        assert_eq!(sisa_nilai(60_000, dari, akhir, date(2027, 1, 30)), 2_000);
        assert_eq!(sisa_nilai(60_000, dari, akhir, date(2027, 1, 31)), 0);
        // Masa yang belum mulai masih utuh.
        assert_eq!(sisa_nilai(60_000, dari, akhir, date(2026, 12, 1)), 60_000);
    }
}
