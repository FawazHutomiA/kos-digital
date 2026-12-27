//! Aturan laporan: hunian pada satu tanggal dan umur tunggakan.

use jiff::civil::Date;

/// Kelompok umur tunggakan dalam hari setelah jatuh tempo. Yang terakhir tanpa batas.
pub const UMUR: [(i32, Option<i32>); 4] = [(1, Some(7)), (8, Some(30)), (31, Some(90)), (91, None)];

/// Letak kelompok di `UMUR`. Kosong bila belum lewat jatuh tempo.
pub fn kelompok_umur(hari: i32) -> Option<usize> {
    UMUR.iter()
        .position(|(dari, sampai)| hari >= *dari && sampai.is_none_or(|s| hari <= s))
}

/// Penghuni menempati kamarnya pada malam tanggal itu. Pada hari keluarnya
/// kamar sudah kosong, sama seperti di daftar kamar.
pub fn tinggal_pada(mulai: Date, berakhir: Option<Date>, tanggal: Date) -> bool {
    mulai <= tanggal && berakhir.is_none_or(|b| b > tanggal)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn setiap_umur_masuk_tepat_satu_kelompok() {
        for (hari, letak) in [
            (0, None),
            (1, Some(0)),
            (7, Some(0)),
            (8, Some(1)),
            (30, Some(1)),
            (31, Some(2)),
            (90, Some(2)),
            (91, Some(3)),
            (4000, Some(3)),
        ] {
            assert_eq!(kelompok_umur(hari), letak, "{hari} hari");
        }
    }

    #[test]
    fn hari_pertama_dihitung_dan_hari_keluar_tidak() {
        let (mulai, akhir) = (date(2026, 1, 10), date(2026, 2, 10));
        assert!(!tinggal_pada(mulai, None, date(2026, 1, 9)));
        assert!(tinggal_pada(mulai, None, mulai));
        assert!(tinggal_pada(mulai, Some(akhir), date(2026, 2, 9)));
        assert!(!tinggal_pada(mulai, Some(akhir), akhir));
    }
}
