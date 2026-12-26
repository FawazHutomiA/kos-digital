//! Menilai apakah pekerjaan terjadwal masih berjalan dari detak terakhirnya.

use jiff::{SignedDuration, Timestamp};

/// Jadwal berjalan sekali sehari, dan Vercel boleh bergeser sampai satu jam.
/// Detak yang lebih tua dari ini berarti ada jadwal yang terlewat.
pub const BATAS_DETAK: SignedDuration = SignedDuration::from_hours(26);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kondisi {
    Berjalan,
    Berhenti,
    BelumPernah,
}

pub fn kondisi(terakhir: Option<Timestamp>, sekarang: Timestamp) -> Kondisi {
    match terakhir {
        None => Kondisi::BelumPernah,
        Some(t) if sekarang.duration_since(t) <= BATAS_DETAK => Kondisi::Berjalan,
        Some(_) => Kondisi::Berhenti,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kondisi_mengikuti_umur_detak() {
        let sekarang: Timestamp = "2026-12-26T03:00:00Z".parse().expect("waktu sah");
        let lalu = |detik| Some(sekarang - SignedDuration::from_secs(detik));
        let batas = BATAS_DETAK.as_secs();

        assert_eq!(kondisi(None, sekarang), Kondisi::BelumPernah);
        assert_eq!(kondisi(lalu(0), sekarang), Kondisi::Berjalan);
        assert_eq!(kondisi(lalu(batas), sekarang), Kondisi::Berjalan);
        assert_eq!(kondisi(lalu(batas + 1), sekarang), Kondisi::Berhenti);
        // Jam server yang sedikit berbeda tidak boleh membuat layanan tampak mati.
        assert_eq!(kondisi(lalu(-5), sekarang), Kondisi::Berjalan);
    }
}
