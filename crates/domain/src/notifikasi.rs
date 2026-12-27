//! Kapan pengingat tagihan dikirim, dan bunyinya.

/// Hari yang bisa dipilih owner, dihitung dari jatuh tempo.
pub const PILIHAN_HARI: [i16; 9] = [-14, -7, -3, -1, 0, 1, 3, 7, 14];

/// Jam paling pagi dan paling malam di lokasi kos.
pub const JAM_AWAL: i16 = 6;
pub const JAM_AKHIR: i16 = 20;

/// Pengingat yang berlaku hari ini. `selisih` adalah jumlah hari sejak jatuh
/// tempo, negatif bila belum.
///
/// Jadwal yang terlewat sehari masih disusul. Lebih dari itu dilewati, supaya
/// penghuni tidak menerima pengingat yang sudah basi.
pub fn pengingat(jadwal: &[i16], selisih: i32) -> Option<i16> {
    let hari = jadwal
        .iter()
        .copied()
        .filter(|h| i32::from(*h) <= selisih)
        .max()?;
    (selisih - i32::from(hari) <= 1).then_some(hari)
}

/// Pengingat hanya dikirim sejak jam pilihan owner sampai sebelum pukul 21.
pub fn waktunya(jam: i16, sekarang: i16) -> bool {
    (jam..=JAM_AKHIR).contains(&sekarang)
}

pub fn sebutan_tempo(selisih: i32) -> String {
    match selisih {
        ..=-2 => format!("jatuh tempo {} hari lagi", -selisih),
        -1 => "jatuh tempo besok".to_owned(),
        0 => "jatuh tempo hari ini".to_owned(),
        _ => format!("sudah lewat jatuh tempo {selisih} hari"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAWAAN: [i16; 4] = [-7, -1, 0, 3];

    #[test]
    fn pengingat_jatuh_pada_harinya_dan_disusul_paling_lama_sehari() {
        let hasil: Vec<Option<i16>> = (-9..=6).map(|s| pengingat(&BAWAAN, s)).collect();
        let harapan = [
            None,
            None,
            Some(-7),
            Some(-7),
            None,
            None,
            None,
            None,
            Some(-1),
            Some(0),
            Some(0),
            None,
            Some(3),
            Some(3),
            None,
            None,
        ];
        assert_eq!(hasil, harapan);
        assert_eq!(pengingat(&[], 0), None);
    }

    #[test]
    fn tidak_ada_pengingat_di_malam_hari() {
        let jam: Vec<i16> = (0..24).filter(|j| waktunya(18, *j)).collect();
        assert_eq!(jam, [18, 19, 20]);
        assert!(!waktunya(8, 7));
        assert!(waktunya(8, 8));
    }

    #[test]
    fn sebutan_mengikuti_hari_sebenarnya() {
        assert_eq!(sebutan_tempo(-7), "jatuh tempo 7 hari lagi");
        assert_eq!(sebutan_tempo(-1), "jatuh tempo besok");
        assert_eq!(sebutan_tempo(0), "jatuh tempo hari ini");
        assert_eq!(sebutan_tempo(4), "sudah lewat jatuh tempo 4 hari");
    }
}
