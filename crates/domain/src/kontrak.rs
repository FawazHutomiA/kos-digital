//! Aturan kontrak: tahapnya, ketentuan yang berlaku, dan hitungan uang jaminan.

use jiff::civil::Date;

/// Lama satu periode bayar, dalam bulan.
pub const PERIODE: [i16; 4] = [1, 3, 6, 12];

/// Versi pemberitahuan data pribadi yang disetujui penghuni. Naikkan bila isinya
/// berubah, bersama teksnya di `apps/web/komponen/pemberitahuan-data.tsx`.
pub const VERSI_PERSETUJUAN: i16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Usulan,
    Aktif,
    Selesai,
    Batal,
}

impl Status {
    pub const SEMUA: [Self; 4] = [Self::Usulan, Self::Aktif, Self::Selesai, Self::Batal];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Usulan => "usulan",
            Self::Aktif => "aktif",
            Self::Selesai => "selesai",
            Self::Batal => "batal",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|s| s.teks() == teks)
    }
}

/// Status yang dilihat pengguna. Sebagian ditentukan tanggal, bukan disimpan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tahap {
    Usulan,
    AkanMasuk,
    Aktif,
    AkanKeluar,
    Selesai,
    Batal,
}

pub fn tahap(status: Status, mulai: Date, rencana_keluar: Option<Date>, hari_ini: Date) -> Tahap {
    match status {
        Status::Usulan => Tahap::Usulan,
        Status::Selesai => Tahap::Selesai,
        Status::Batal => Tahap::Batal,
        Status::Aktif if mulai > hari_ini => Tahap::AkanMasuk,
        Status::Aktif if rencana_keluar.is_some() => Tahap::AkanKeluar,
        Status::Aktif => Tahap::Aktif,
    }
}

/// Urutan ketentuan yang berlaku pada tanggal itu. Sebelum kontrak mulai, yang
/// dipakai adalah ketentuan pertama. `berlaku` urut dari yang terlama.
pub fn ketentuan_pada(berlaku: &[Date], tanggal: Date) -> Option<usize> {
    if berlaku.is_empty() {
        return None;
    }
    Some(
        berlaku
            .iter()
            .rposition(|b| *b <= tanggal)
            .unwrap_or_default(),
    )
}

/// Yang tersisa setelah uang jaminan dipotong. Salah satunya selalu nol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitunganJaminan {
    pub potongan: i64,
    pub dikembalikan: i64,
    /// Yang masih harus dibayar penghuni karena jaminannya tidak cukup.
    pub kurang: i64,
}

pub fn hitung_jaminan(jaminan: i64, potongan: impl IntoIterator<Item = i64>) -> HitunganJaminan {
    let potongan = potongan.into_iter().sum::<i64>();
    HitunganJaminan {
        potongan,
        dikembalikan: (jaminan - potongan).max(0),
        kurang: (potongan - jaminan).max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn tahap_mengikuti_tanggal() {
        let ini = date(2027, 1, 10);
        let t = |mulai, keluar| tahap(Status::Aktif, mulai, keluar, ini);
        assert_eq!(t(date(2027, 1, 11), None), Tahap::AkanMasuk);
        assert_eq!(t(ini, None), Tahap::Aktif);
        assert_eq!(
            t(date(2026, 1, 1), Some(date(2027, 2, 1))),
            Tahap::AkanKeluar
        );
        for (status, hasil) in [
            (Status::Usulan, Tahap::Usulan),
            (Status::Selesai, Tahap::Selesai),
            (Status::Batal, Tahap::Batal),
        ] {
            assert_eq!(tahap(status, date(2030, 1, 1), Some(ini), ini), hasil);
        }
    }

    #[test]
    fn ketentuan_berganti_pada_tanggalnya() {
        let berlaku = [date(2026, 1, 1), date(2027, 1, 1)];
        assert_eq!(ketentuan_pada(&berlaku, date(2025, 1, 1)), Some(0));
        assert_eq!(ketentuan_pada(&berlaku, date(2026, 12, 31)), Some(0));
        assert_eq!(ketentuan_pada(&berlaku, date(2027, 1, 1)), Some(1));
        assert_eq!(ketentuan_pada(&[], date(2027, 1, 1)), None);
    }

    #[test]
    fn jaminan_dikembalikan_atau_masih_kurang() {
        let h = |jaminan, potongan: &[i64]| hitung_jaminan(jaminan, potongan.iter().copied());
        assert_eq!(h(500_000, &[]).dikembalikan, 500_000);
        let sebagian = h(500_000, &[150_000, 50_000]);
        assert_eq!((sebagian.dikembalikan, sebagian.kurang), (300_000, 0));
        let lebih = h(500_000, &[700_000]);
        assert_eq!((lebih.dikembalikan, lebih.kurang), (0, 200_000));
        assert_eq!(h(0, &[1]).kurang, 1);
    }

    #[test]
    fn status_bolak_balik() {
        for s in Status::SEMUA {
            assert_eq!(Status::dari_teks(s.teks()), Some(s));
        }
    }
}
