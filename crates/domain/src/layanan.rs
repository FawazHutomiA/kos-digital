//! Menilai apakah sebuah layanan latar masih berjalan dari detak terakhirnya.

use jiff::{SignedDuration, Timestamp};

/// Seberapa sering layanan latar mengirim detak.
pub const JEDA_DETAK: SignedDuration = SignedDuration::from_secs(15);

/// Detak yang lebih tua dari ini berarti layanan dianggap berhenti.
pub const BATAS_DETAK: SignedDuration = SignedDuration::from_secs(60);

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

        assert_eq!(kondisi(None, sekarang), Kondisi::BelumPernah);
        assert_eq!(kondisi(lalu(0), sekarang), Kondisi::Berjalan);
        assert_eq!(kondisi(lalu(60), sekarang), Kondisi::Berjalan);
        assert_eq!(kondisi(lalu(61), sekarang), Kondisi::Berhenti);
        // Jam server yang sedikit berbeda tidak boleh membuat layanan tampak mati.
        assert_eq!(kondisi(lalu(-5), sekarang), Kondisi::Berjalan);
    }
}
