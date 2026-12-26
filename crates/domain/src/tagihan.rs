//! Aturan uang: periode tagihan, denda, pembagian pembayaran, dan status bayar.
//!
//! Pembagian pembayaran ke tagihan tidak pernah disimpan. Semuanya dihitung ulang
//! dari pembayaran yang sah, sehingga pembatalan tidak meninggalkan sisa hitungan.

use jiff::{ToSpan, civil::Date};

/// Tagihan disebut segera jatuh tempo sejak sekian hari sebelumnya.
pub const SEGERA_HARI: i32 = 7;

/// Tagihan yang boleh terbit dalam satu kali jalan. Hanya pengaman.
const BATAS_TERBIT: usize = 240;

// ── Periode ─────────────────────────────────────────────────────────────────

/// Tanggal tagih di bulan itu. Tanggal 31 menjadi hari terakhir di bulan pendek.
fn di_bulan(bulan: Date, tanggal_tagih: i16) -> Date {
    let hari = i32::from(tanggal_tagih.clamp(1, 31)).min(i32::from(bulan.days_in_month()));
    bulan
        .first_of_month()
        .saturating_add((i64::from(hari) - 1).days())
}

/// Tanggal tagih pertama setelah tanggal ini.
pub fn tagih_setelah(t: Date, tanggal_tagih: i16) -> Date {
    let bulan_ini = di_bulan(t, tanggal_tagih);
    if bulan_ini > t {
        bulan_ini
    } else {
        di_bulan(t.first_of_month().saturating_add(1.month()), tanggal_tagih)
    }
}

/// Tanggal tagih terakhir sampai tanggal ini.
fn tagih_sampai(t: Date, tanggal_tagih: i16) -> Date {
    let bulan_ini = di_bulan(t, tanggal_tagih);
    if bulan_ini <= t {
        bulan_ini
    } else {
        di_bulan(t.first_of_month().saturating_sub(1.month()), tanggal_tagih)
    }
}

/// Awal periode berikutnya. Periode yang tidak dimulai pada tanggal tagih hanya
/// berjalan sampai tanggal tagih terdekat.
fn periode_setelah(dari: Date, tanggal_tagih: i16, bulan: i16) -> Date {
    if tagih_sampai(dari, tanggal_tagih) == dari {
        let tujuan = dari
            .first_of_month()
            .saturating_add(i64::from(bulan).months());
        di_bulan(tujuan, tanggal_tagih)
    } else {
        tagih_setelah(dari, tanggal_tagih)
    }
}

fn hari(dari: Date, sampai: Date) -> i32 {
    (sampai - dari).get_days()
}

/// Sewa dari satu tanggal sampai sebelum tanggal lain. Bulan penuh dihitung
/// penuh, dan bulan yang terpotong dihitung per hari.
fn sewa(harga: i64, dari: Date, sampai: Date, tanggal_tagih: i16) -> i64 {
    let mut jumlah = 0;
    let mut awal = dari;
    while awal < sampai {
        let akhir = tagih_setelah(awal, tanggal_tagih);
        let sebulan = i64::from(hari(tagih_sampai(awal, tanggal_tagih), akhir));
        let ujung = akhir.min(sampai);
        // Ditambah setengah penyebut supaya dibulatkan ke rupiah terdekat.
        jumlah += (harga * i64::from(hari(awal, ujung)) + sebulan / 2) / sebulan;
        awal = ujung;
    }
    jumlah
}

/// Harga dan periode yang berlaku mulai satu tanggal, urut dari yang terlama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ketentuan {
    pub berlaku: Date,
    pub harga: i64,
    pub periode_bulan: i16,
}

/// Yang dibutuhkan untuk menyusun tagihan satu kontrak.
#[derive(Debug, Clone)]
pub struct Jadwal {
    pub mulai: Date,
    pub tanggal_tagih: i16,
    /// Akhir masa sewa. Tidak ada tagihan yang dimulai pada atau setelahnya.
    pub sampai: Option<Date>,
    /// Hari terakhir tinggal. Tidak ada tagihan yang dimulai setelahnya.
    pub keluar: Option<Date>,
    pub ketentuan: Vec<Ketentuan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Periode {
    /// Awal periode, sekaligus jatuh temponya.
    pub dari: Date,
    /// Awal periode berikutnya.
    pub sampai: Date,
    pub jumlah: i64,
}

impl Jadwal {
    fn ketentuan(&self, tanggal: Date) -> Option<Ketentuan> {
        let berlaku: Vec<Date> = self.ketentuan.iter().map(|k| k.berlaku).collect();
        crate::kontrak::ketentuan_pada(&berlaku, tanggal)
            .and_then(|i| self.ketentuan.get(i))
            .copied()
    }

    /// Kontrak yang ditulis sampai 30 Juni dan sampai 1 Juli berarti sama bila
    /// tanggal tagihnya 1, jadi selisih satu hari tidak memotong tagihan.
    fn batas(&self) -> Option<Date> {
        self.sampai.map(|s| {
            let berikut = tagih_setelah(s, self.tanggal_tagih);
            if hari(s, berikut) == 1 { berikut } else { s }
        })
    }

    /// Periode yang dimulai pada tanggal ini, atau kosong bila kontraknya sudah habis.
    pub fn periode(&self, dari: Date) -> Option<Periode> {
        if self.sampai.is_some_and(|s| dari >= s) || self.keluar.is_some_and(|k| dari > k) {
            return None;
        }
        let k = self.ketentuan(dari)?;
        let berikut = periode_setelah(dari, self.tanggal_tagih, k.periode_bulan);
        let sampai = self.batas().map_or(berikut, |b| b.min(berikut));
        Some(Periode {
            dari,
            sampai,
            jumlah: sewa(k.harga, dari, sampai, self.tanggal_tagih),
        })
    }

    /// Sama dengan `periode`, dipotong bila periode lain sudah menempati tanggal itu.
    fn periode_sebelum(&self, dari: Date, lain: Option<Date>) -> Option<Periode> {
        let p = self.periode(dari)?;
        let Some(lain) = lain.filter(|l| *l < p.sampai) else {
            return Some(p);
        };
        let harga = self.ketentuan(dari)?.harga;
        Some(Periode {
            sampai: lain,
            jumlah: sewa(harga, dari, lain, self.tanggal_tagih),
            ..p
        })
    }

    /// Awal periode pertama pada atau setelah tanggal ini.
    pub fn awal_sejak(&self, tanggal: Date) -> Date {
        let mut dari = self.mulai;
        while dari < tanggal {
            let bulan = self.ketentuan(dari).map_or(1, |k| k.periode_bulan);
            dari = periode_setelah(dari, self.tanggal_tagih, bulan);
        }
        dari
    }

    /// Awal periode yang sedang berjalan, atau awal kontrak bila belum mulai.
    pub fn awal_berjalan(&self, hari_ini: Date) -> Date {
        let mut dari = self.mulai;
        loop {
            let bulan = self.ketentuan(dari).map_or(1, |k| k.periode_bulan);
            let berikut = periode_setelah(dari, self.tanggal_tagih, bulan);
            if berikut > hari_ini || berikut <= dari {
                return dari;
            }
            dari = berikut;
        }
    }

    /// Tagihan yang belum terbit, sampai tersedia satu yang belum lunas dan belum
    /// lewat. Hasilnya kosong bila semuanya sudah ada, jadi aman diulang.
    ///
    /// `ada` berisi tagihan sewa yang sudah terbit, urut dari yang terlama.
    pub fn kurang(
        &self,
        sejak: Date,
        aturan: Aturan,
        ada: &[(Date, Tagihan)],
        bayar: &[Bayar],
        hari_ini: Date,
    ) -> Vec<Periode> {
        let mut semua = ada.to_vec();
        let mut baru = Vec::new();
        let mut dari = sejak;
        while baru.len() < BATAS_TERBIT {
            let Some(i) = semua.iter().position(|(_, t)| t.jatuh_tempo == dari) else {
                let berikut = semua.iter().map(|(_, t)| t.jatuh_tempo).find(|d| *d > dari);
                let Some(p) = self.periode_sebelum(dari, berikut) else {
                    break;
                };
                let tagihan = Tagihan {
                    jatuh_tempo: p.dari,
                    jumlah: p.jumlah,
                    aturan,
                    denda_dihapus: false,
                    batal: false,
                };
                let letak = semua.partition_point(|(_, t)| t.jatuh_tempo < p.dari);
                semua.insert(letak, (p.sampai, tagihan));
                baru.push(p);
                continue;
            };
            let terakhir = i + 1 == semua.len();
            let (sampai, t) = semua[i];
            if terakhir && t.jatuh_tempo >= hari_ini && !t.batal {
                let isi: Vec<Tagihan> = semua.iter().map(|(_, t)| *t).collect();
                let h = hitung(&isi, bayar, hari_ini);
                if t.jumlah == 0 || h.posisi[i].sisa(&t) > 0 {
                    break;
                }
            }
            if sampai <= dari {
                break;
            }
            dari = sampai;
        }
        baru
    }
}

// ── Denda ───────────────────────────────────────────────────────────────────

/// Aturan denda. Disalin ke setiap tagihan saat terbit, jadi perubahannya tidak
/// berlaku surut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aturan {
    pub tenggang_hari: i16,
    pub denda_per_hari: i64,
    pub denda_maks: i64,
}

impl Aturan {
    pub const BAWAAN: Self = Self {
        tenggang_hari: 3,
        denda_per_hari: 10_000,
        denda_maks: 150_000,
    };
    pub const TANPA_DENDA: Self = Self {
        tenggang_hari: 0,
        denda_per_hari: 0,
        denda_maks: 0,
    };

    /// Denda bila pokoknya baru lunas pada tanggal ini.
    pub fn denda(&self, jatuh_tempo: Date, lunas: Date) -> i64 {
        let telat = i64::from(hari(jatuh_tempo, lunas)) - i64::from(self.tenggang_hari);
        (telat.max(0) * self.denda_per_hari).min(self.denda_maks)
    }
}

// ── Pembayaran ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tagihan {
    pub jatuh_tempo: Date,
    pub jumlah: i64,
    pub aturan: Aturan,
    pub denda_dihapus: bool,
    pub batal: bool,
}

/// Pembayaran yang sudah sah. Tanggalnya tanggal uang diterima, bukan disahkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bayar {
    pub tanggal: Date,
    pub jumlah: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Posisi {
    pub denda: i64,
    pub terbayar: i64,
}

impl Posisi {
    pub fn sisa(&self, t: &Tagihan) -> i64 {
        if t.batal {
            0
        } else {
            t.jumlah + self.denda - self.terbayar
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hitungan {
    /// Satu untuk setiap tagihan, dengan urutan yang sama.
    pub posisi: Vec<Posisi>,
    /// Uang yang belum terpakai untuk tagihan mana pun.
    pub saldo: i64,
}

/// Bagi pembayaran ke tagihan. Tagihan tertua ditutup lebih dulu, dan di setiap
/// tagihan pokoknya lebih dulu daripada dendanya.
///
/// Denda berhenti bertambah pada tanggal pokoknya lunas. Tagihan harus urut dari
/// yang terlama. Pembayaran boleh tidak urut.
pub fn hitung(tagihan: &[Tagihan], bayar: &[Bayar], hari_ini: Date) -> Hitungan {
    let mut bayar = bayar.to_vec();
    bayar.sort_by_key(|b| b.tanggal);
    let denda = |t: &Tagihan, lunas: Date| {
        if t.batal || t.denda_dihapus || t.jumlah == 0 {
            0
        } else {
            t.aturan.denda(t.jatuh_tempo, lunas)
        }
    };
    let mut posisi = vec![Posisi::default(); tagihan.len()];
    let mut saldo = 0;
    for b in bayar {
        let mut uang = b.jumlah;
        for (t, p) in tagihan.iter().zip(&mut posisi).filter(|(t, _)| !t.batal) {
            if uang == 0 {
                break;
            }
            if p.terbayar < t.jumlah {
                let pokok = uang.min(t.jumlah - p.terbayar);
                p.terbayar += pokok;
                uang -= pokok;
                if p.terbayar < t.jumlah {
                    break;
                }
                p.denda = denda(t, b.tanggal);
            }
            let sisa = uang.min(t.jumlah + p.denda - p.terbayar);
            p.terbayar += sisa;
            uang -= sisa;
        }
        saldo += uang;
    }
    for (t, p) in tagihan.iter().zip(&mut posisi) {
        if p.terbayar < t.jumlah {
            p.denda = denda(t, hari_ini);
        }
    }
    Hitungan { posisi, saldo }
}

// ── Status ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StatusTagihan {
    Menunggak,
    Segera,
    Mendatang,
    Lunas,
    Batal,
}

pub fn status_tagihan(t: &Tagihan, p: &Posisi, hari_ini: Date) -> StatusTagihan {
    if t.batal {
        StatusTagihan::Batal
    } else if p.sisa(t) == 0 {
        StatusTagihan::Lunas
    } else {
        match hari(hari_ini, t.jatuh_tempo) {
            ..0 => StatusTagihan::Menunggak,
            0..=SEGERA_HARI => StatusTagihan::Segera,
            _ => StatusTagihan::Mendatang,
        }
    }
}

/// Status bayar satu penghuni, yang juga menjadi warna kamarnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBayar {
    Menunggak,
    Segera,
    /// Tidak ada yang harus dibayar dalam waktu dekat.
    Lunas,
}

pub fn status_bayar(tagihan: impl IntoIterator<Item = StatusTagihan>) -> StatusBayar {
    match tagihan.into_iter().min() {
        Some(StatusTagihan::Menunggak) => StatusBayar::Menunggak,
        Some(StatusTagihan::Segera) => StatusBayar::Segera,
        _ => StatusBayar::Lunas,
    }
}

// ── Kuitansi ────────────────────────────────────────────────────────────────

/// Jumlah uang dalam kata, misalnya "satu juta lima ratus ribu".
pub fn terbilang(n: i64) -> String {
    const SATUAN: [&str; 12] = [
        "nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan",
        "sepuluh", "sebelas",
    ];
    let gabung = |depan: String, sisa: i64| {
        if sisa == 0 {
            depan
        } else {
            format!("{depan} {}", terbilang(sisa))
        }
    };
    match n {
        ..0 => format!("minus {}", terbilang(n.saturating_neg())),
        0..12 => usize::try_from(n)
            .ok()
            .and_then(|i| SATUAN.get(i))
            .map_or_else(String::new, |s| (*s).to_owned()),
        12..20 => format!("{} belas", terbilang(n - 10)),
        20..100 => gabung(format!("{} puluh", terbilang(n / 10)), n % 10),
        100..200 => gabung("seratus".into(), n - 100),
        200..1_000 => gabung(format!("{} ratus", terbilang(n / 100)), n % 100),
        1_000..2_000 => gabung("seribu".into(), n - 1_000),
        2_000..1_000_000 => gabung(format!("{} ribu", terbilang(n / 1_000)), n % 1_000),
        1_000_000..1_000_000_000 => {
            gabung(format!("{} juta", terbilang(n / 1_000_000)), n % 1_000_000)
        }
        _ => gabung(
            format!("{} miliar", terbilang(n / 1_000_000_000)),
            n % 1_000_000_000,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const HARGA: i64 = 1_000_000;

    fn jadwal(mulai: Date, tanggal_tagih: i16, periode_bulan: i16) -> Jadwal {
        Jadwal {
            mulai,
            tanggal_tagih,
            sampai: None,
            keluar: None,
            ketentuan: vec![Ketentuan {
                berlaku: mulai,
                harga: HARGA,
                periode_bulan,
            }],
        }
    }

    fn tagihan(jatuh_tempo: Date) -> Tagihan {
        Tagihan {
            jatuh_tempo,
            jumlah: HARGA,
            aturan: Aturan::BAWAAN,
            denda_dihapus: false,
            batal: false,
        }
    }

    /// Terbitkan yang kurang, lalu kembalikan semua tagihannya.
    fn terbitkan(
        j: &Jadwal,
        sejak: Date,
        ada: &[(Date, Tagihan)],
        bayar: &[Bayar],
        ini: Date,
    ) -> Vec<(Date, Tagihan)> {
        let mut semua = ada.to_vec();
        for p in j.kurang(sejak, Aturan::BAWAAN, ada, bayar, ini) {
            let t = Tagihan {
                jumlah: p.jumlah,
                ..tagihan(p.dari)
            };
            semua.push((p.sampai, t));
        }
        semua.sort_by_key(|(_, t)| t.jatuh_tempo);
        semua
    }

    fn awal(semua: &[(Date, Tagihan)]) -> Vec<String> {
        semua
            .iter()
            .map(|(_, t)| t.jatuh_tempo.to_string())
            .collect()
    }

    // ── Kasus dari prototipe ────────────────────────────────────────────────

    #[test]
    fn denda_mulai_setelah_tenggang_dan_ada_batasnya() {
        let ini = date(2026, 3, 10);
        let d = |telat: i64| Aturan::BAWAAN.denda(ini.saturating_sub(telat.days()), ini);
        assert_eq!(d(3), 0);
        assert_eq!(d(4), 10_000);
        assert_eq!(d(100), 150_000);
        assert_eq!(d(-5), 0);
    }

    #[test]
    fn denda_berhenti_pada_tanggal_lunas() {
        let t = [tagihan(date(2026, 1, 1))];
        // Lunas pada hari kelima, jadi dua hari di luar tenggang.
        let b = [Bayar {
            tanggal: date(2026, 1, 6),
            jumlah: HARGA,
        }];
        let h = hitung(&t, &b, date(2026, 6, 1));
        assert_eq!(h.posisi[0].denda, 20_000);
        assert_eq!(h.posisi[0].sisa(&t[0]), 20_000);
    }

    #[test]
    fn status_mengikuti_jarak_jatuh_tempo() {
        let ini = date(2026, 3, 10);
        let s = |geser: i64| {
            let t = tagihan(ini.saturating_add(geser.days()));
            status_bayar([status_tagihan(&t, &Posisi::default(), ini)])
        };
        assert_eq!(s(-1), StatusBayar::Menunggak);
        assert_eq!(s(0), StatusBayar::Segera);
        assert_eq!(s(7), StatusBayar::Segera);
        assert_eq!(s(8), StatusBayar::Lunas);
        assert_eq!(status_bayar([]), StatusBayar::Lunas);
    }

    #[test]
    fn tanggal_31_melewati_bulan_pendek() {
        let b = |dari, tanggal| periode_setelah(dari, tanggal, 1);
        assert_eq!(b(date(2026, 1, 31), 31), date(2026, 2, 28));
        assert_eq!(b(date(2026, 2, 28), 31), date(2026, 3, 31));
        assert_eq!(b(date(2026, 12, 15), 15), date(2027, 1, 15));
        assert_eq!(b(date(2028, 1, 30), 30), date(2028, 2, 29));
        assert_eq!(b(date(2028, 2, 29), 30), date(2028, 3, 30));
    }

    #[test]
    fn selalu_ada_satu_tagihan_mendatang() {
        let j = jadwal(date(2025, 12, 10), 10, 1);
        let ini = date(2026, 3, 1);
        let semua = terbitkan(&j, j.mulai, &[], &[], ini);
        assert_eq!(
            awal(&semua),
            ["2025-12-10", "2026-01-10", "2026-02-10", "2026-03-10"]
        );
        // Dijalankan dua kali tidak menambah apa pun.
        assert_eq!(terbitkan(&j, j.mulai, &semua, &[], ini), semua);
        // Semuanya lunas, jadi yang berikutnya terbit.
        let b = [Bayar {
            tanggal: ini,
            jumlah: 10 * HARGA,
        }];
        let lunas = terbitkan(&j, j.mulai, &semua, &b, ini);
        // Kelebihannya menutup bulan-bulan berikutnya, dan tetap ada satu yang belum lunas.
        let isi: Vec<Tagihan> = lunas.iter().map(|(_, t)| *t).collect();
        let h = hitung(&isi, &b, ini);
        assert_eq!(h.saldo, 0);
        assert!(h.posisi.last().expect("ada").sisa(isi.last().expect("ada")) > 0);
        // Empat bulan sewa, dan tiga di antaranya kena denda penuh.
        let pas = [Bayar {
            tanggal: ini,
            jumlah: 4 * HARGA + 450_000,
        }];
        let lunas = terbitkan(&j, j.mulai, &semua, &pas, ini);
        assert_eq!(lunas.last().expect("ada").1.jatuh_tempo, date(2026, 4, 10));
        assert_eq!(lunas.len(), 5);
    }

    #[test]
    fn kontrak_yang_habis_tidak_ditagih_lagi() {
        let mut j = jadwal(date(2025, 12, 10), 10, 1);
        j.sampai = Some(date(2026, 2, 10));
        let semua = terbitkan(&j, j.mulai, &[], &[], date(2026, 5, 1));
        assert_eq!(awal(&semua), ["2025-12-10", "2026-01-10"]);
        j.sampai = None;
        j.keluar = Some(date(2026, 2, 10));
        let semua = terbitkan(&j, j.mulai, &[], &[], date(2026, 5, 1));
        assert_eq!(awal(&semua), ["2025-12-10", "2026-01-10", "2026-02-10"]);
    }

    #[test]
    fn tunggakan_termasuk_denda() {
        let t = [tagihan(date(2026, 1, 1)), tagihan(date(2026, 2, 1))];
        let h = hitung(&t, &[], date(2026, 2, 6));
        let sisa: i64 = h.posisi.iter().zip(&t).map(|(p, t)| p.sisa(t)).sum();
        assert_eq!(sisa, 2 * HARGA + 150_000 + 20_000);
    }

    // ── Kasus tambahan ──────────────────────────────────────────────────────

    #[test]
    fn periode_panjang_dan_tanggal_31() {
        for (bulan, harap) in [
            (3, ["2025-11-30", "2026-02-28", "2026-05-31"]),
            (6, ["2025-11-30", "2026-05-31", "2026-11-30"]),
            (12, ["2025-11-30", "2026-11-30", "2027-11-30"]),
        ] {
            let mut dari = date(2025, 11, 30);
            let j = jadwal(dari, 31, bulan);
            for h in harap {
                let p = j.periode(dari).expect("ada");
                assert_eq!(p.dari.to_string(), h);
                assert_eq!(p.jumlah, HARGA * i64::from(bulan));
                dari = p.sampai;
            }
        }
    }

    #[test]
    fn bulan_yang_terpotong_dihitung_per_hari() {
        // Masuk 16 Januari dan ditagih setiap tanggal 1: 16 dari 31 hari.
        let mut j = jadwal(date(2026, 1, 16), 1, 1);
        let p = j.periode(j.mulai).expect("ada");
        assert_eq!((p.sampai, p.jumlah), (date(2026, 2, 1), 516_129));
        assert_eq!(j.periode(p.sampai).expect("ada").jumlah, HARGA);
        // Masa sewanya habis di tengah bulan.
        j.sampai = Some(date(2026, 6, 16));
        let akhir = j.periode(date(2026, 6, 1)).expect("ada");
        assert_eq!((akhir.sampai, akhir.jumlah), (date(2026, 6, 16), 500_000));
        // "Sampai 30 Juni" dan "sampai 1 Juli" sama-sama sebulan penuh.
        for s in [date(2026, 6, 30), date(2026, 7, 1)] {
            j.sampai = Some(s);
            assert_eq!(j.periode(date(2026, 6, 1)).expect("ada").jumlah, HARGA);
        }
    }

    #[test]
    fn harga_baru_berlaku_di_periode_berikutnya() {
        let mut j = jadwal(date(2026, 1, 10), 10, 1);
        j.ketentuan.push(Ketentuan {
            berlaku: date(2026, 2, 1),
            harga: 1_200_000,
            periode_bulan: 3,
        });
        let semua = terbitkan(&j, j.mulai, &[], &[], date(2026, 2, 20));
        let isi: Vec<_> = semua
            .iter()
            .map(|(s, t)| (t.jatuh_tempo, *s, t.jumlah))
            .collect();
        assert_eq!(
            isi,
            [
                (date(2026, 1, 10), date(2026, 2, 10), HARGA),
                (date(2026, 2, 10), date(2026, 5, 10), 3_600_000),
                (date(2026, 5, 10), date(2026, 8, 10), 3_600_000),
            ]
        );
    }

    #[test]
    fn tagihan_dimulai_dari_tanggal_yang_diminta() {
        let j = jadwal(date(2025, 1, 31), 31, 1);
        let ini = date(2026, 3, 5);
        assert_eq!(j.awal_berjalan(ini), date(2026, 2, 28));
        assert_eq!(j.awal_sejak(ini), date(2026, 3, 31));
        assert_eq!(j.awal_sejak(date(2024, 1, 1)), j.mulai);
        assert_eq!(j.awal_berjalan(date(2024, 1, 1)), j.mulai);
        let semua = terbitkan(&j, date(2026, 2, 28), &[], &[], ini);
        assert_eq!(awal(&semua), ["2026-02-28", "2026-03-31"]);
    }

    #[test]
    fn cicilan_menutup_yang_tertua_dan_pokok_lebih_dulu() {
        let t = [tagihan(date(2026, 1, 1)), tagihan(date(2026, 2, 1))];
        let bayar = |daftar: &[(Date, i64)]| {
            let b: Vec<Bayar> = daftar
                .iter()
                .map(|(tanggal, jumlah)| Bayar {
                    tanggal: *tanggal,
                    jumlah: *jumlah,
                })
                .collect();
            hitung(&t, &b, date(2026, 2, 1))
        };
        let satu = bayar(&[(date(2026, 1, 1), 400_000)]);
        assert_eq!(satu.posisi[0].terbayar, 400_000);
        assert_eq!(satu.posisi[0].denda, 150_000, "pokoknya belum lunas");
        // Sisanya dibayar terlambat dua hari di luar tenggang, dendanya 20.000.
        let dua = bayar(&[(date(2026, 1, 1), 400_000), (date(2026, 1, 6), 700_000)]);
        assert_eq!(dua.posisi[0].denda, 20_000);
        assert_eq!(dua.posisi[0].sisa(&t[0]), 0);
        assert_eq!(dua.posisi[1].terbayar, 80_000);
        // Urutan pencatatan tidak mengubah hasilnya.
        let balik = bayar(&[(date(2026, 1, 6), 700_000), (date(2026, 1, 1), 400_000)]);
        assert_eq!(dua, balik);
        let lebih = bayar(&[(date(2026, 1, 1), 2_500_000)]);
        assert_eq!(lebih.saldo, 500_000);
    }

    #[test]
    fn uang_tidak_pernah_hilang() {
        let t: Vec<Tagihan> = (1..=6)
            .map(|b| Tagihan {
                batal: b == 2,
                denda_dihapus: b == 3,
                ..tagihan(date(2026, b, 1))
            })
            .collect();
        for n in 1..40_i64 {
            let bayar: Vec<Bayar> = (0..n)
                .map(|i| Bayar {
                    tanggal: date(2026, 1, 1).saturating_add((i * 11 % 170).days()),
                    jumlah: 37_113 * (i % 7 + 1),
                })
                .collect();
            let h = hitung(&t, &bayar, date(2026, 6, 20));
            let masuk: i64 = bayar.iter().map(|b| b.jumlah).sum();
            let terpakai: i64 = h.posisi.iter().map(|p| p.terbayar).sum();
            assert_eq!(masuk, terpakai + h.saldo);
            for (p, t) in h.posisi.iter().zip(&t) {
                assert!(p.sisa(t) >= 0);
            }
        }
    }

    #[test]
    fn tagihan_batal_dilewati_dan_penggantinya_terbit() {
        let j = jadwal(date(2026, 1, 1), 1, 1);
        let ini = date(2026, 1, 1);
        let mut semua = terbitkan(&j, j.mulai, &[], &[], ini);
        assert_eq!(semua.len(), 1);
        semua[0].1.batal = true;
        let semua = terbitkan(&j, j.mulai, &semua, &[], ini);
        assert_eq!(awal(&semua), ["2026-01-01", "2026-02-01"]);
        let isi: Vec<Tagihan> = semua.iter().map(|(_, t)| *t).collect();
        let b = [Bayar {
            tanggal: ini,
            jumlah: 100,
        }];
        let h = hitung(&isi, &b, ini);
        assert_eq!((h.posisi[0].terbayar, h.posisi[1].terbayar), (0, 100));
    }

    #[test]
    fn celah_di_antara_tagihan_diisi_tanpa_tumpang_tindih() {
        let j = jadwal(date(2026, 1, 1), 1, 3);
        // Februari hilang karena disusun ulang, dan Maret sudah dibatalkan owner.
        let ada = [
            (date(2026, 2, 1), tagihan(date(2026, 1, 1))),
            (
                date(2026, 4, 1),
                Tagihan {
                    batal: true,
                    ..tagihan(date(2026, 3, 1))
                },
            ),
        ];
        let baru = j.kurang(j.mulai, Aturan::BAWAAN, &ada, &[], date(2026, 3, 15));
        assert_eq!(
            baru[0],
            Periode {
                dari: date(2026, 2, 1),
                sampai: date(2026, 3, 1),
                jumlah: HARGA,
            }
        );
        assert_eq!(baru[1].dari, date(2026, 4, 1));
        assert_eq!(baru.len(), 2);
    }

    #[test]
    fn harga_nol_tidak_berputar_terus() {
        let mut j = jadwal(date(2026, 1, 1), 1, 1);
        j.ketentuan[0].harga = 0;
        let semua = terbitkan(&j, j.mulai, &[], &[], date(2026, 2, 15));
        assert_eq!(awal(&semua), ["2026-01-01", "2026-02-01", "2026-03-01"]);
    }

    #[test]
    fn angka_menjadi_kata() {
        for (n, kata) in [
            (0, "nol"),
            (11, "sebelas"),
            (15, "lima belas"),
            (21, "dua puluh satu"),
            (110, "seratus sepuluh"),
            (1_000, "seribu"),
            (1_100_000, "satu juta seratus ribu"),
            (
                1_516_129,
                "satu juta lima ratus enam belas ribu seratus dua puluh sembilan",
            ),
            (2_000_000_001, "dua miliar satu"),
        ] {
            assert_eq!(terbilang(n), kata);
        }
    }
}
