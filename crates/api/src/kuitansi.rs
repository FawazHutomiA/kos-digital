//! Kuitansi PDF. Dibuat saat diminta dari data yang tidak bisa berubah, jadi
//! tidak perlu disimpan.

use jiff::civil::Date;
use kos_domain::tagihan::terbilang;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

pub struct Kuitansi<'a> {
    pub nomor: i64,
    pub organisasi: &'a str,
    pub properti: &'a str,
    pub kamar: &'a str,
    pub penghuni: &'a str,
    pub jumlah: i64,
    pub tanggal: Date,
    pub metode: &'a str,
    pub pencatat: &'a str,
    /// Bagian yang sudah dikembalikan kepada penghuni.
    pub dikembalikan: i64,
    /// Alasan pembatalan, bila pembayarannya sudah dibatalkan.
    pub batal: Option<&'a str>,
}

const BULAN: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

pub fn nomor_kuitansi(n: i64) -> String {
    format!("KW-{n:05}")
}

pub fn tanggal(t: Date) -> String {
    let bulan = usize::try_from(t.month() - 1)
        .ok()
        .and_then(|i| BULAN.get(i))
        .unwrap_or(&"");
    format!("{} {bulan} {}", t.day(), t.year())
}

pub fn rupiah(n: i64) -> String {
    let angka = n.unsigned_abs().to_string();
    let mut hasil = String::from(if n < 0 { "-Rp" } else { "Rp" });
    for (i, c) in angka.chars().enumerate() {
        if i > 0 && (angka.len() - i).is_multiple_of(3) {
            hasil.push('.');
        }
        hasil.push(c);
    }
    hasil
}

/// Huruf bawaan PDF hanya mengenal aksara Latin. Yang lain diganti tanda tanya.
fn latin(teks: &str) -> Vec<u8> {
    teks.chars()
        .map(|c| match u32::from(c) {
            n @ (0x20..=0x7e | 0xa0..=0xff) => u8::try_from(n).unwrap_or(b'?'),
            0x2018 | 0x2019 => b'\'',
            0x201c | 0x201d => b'"',
            0x2013 | 0x2014 => b'-',
            _ => b'?',
        })
        .collect()
}

/// Potong di spasi. Kata yang lebih panjang dari satu baris dipotong paksa.
fn baris(teks: &str, lebar: usize) -> Vec<String> {
    let mut hasil = vec![String::new()];
    for kata in teks.split_whitespace() {
        let huruf: Vec<char> = kata.chars().collect();
        for potong in huruf.chunks(lebar) {
            let potong: String = potong.iter().collect();
            let Some(akhir) = hasil.last_mut() else { break };
            if akhir.is_empty() {
                *akhir = potong;
            } else if akhir.chars().count() + 1 + potong.chars().count() <= lebar {
                akhir.push(' ');
                akhir.push_str(&potong);
            } else {
                hasil.push(potong);
            }
        }
    }
    hasil
}

const BIASA: Name = Name(b"F1");
const TEBAL: Name = Name(b"F2");
const LEBAR: f32 = 420.0;
const TINGGI: f32 = 595.0;
const TEPI: f32 = 36.0;

struct Halaman {
    isi: Content,
    y: f32,
}

impl Halaman {
    fn tulis(&mut self, huruf: Name, ukuran: f32, x: f32, teks: &str) {
        self.isi.begin_text();
        self.isi.set_font(huruf, ukuran);
        self.isi.next_line(x, self.y);
        self.isi.show(Str(&latin(teks)));
        self.isi.end_text();
    }

    fn garis(&mut self) {
        self.isi.set_stroke_gray(0.75);
        self.isi.move_to(TEPI, self.y);
        self.isi.line_to(LEBAR - TEPI, self.y);
        self.isi.stroke();
    }

    fn data(&mut self, judul: &str, nilai: &str) {
        self.isi.set_fill_gray(0.35);
        self.tulis(BIASA, 9.0, TEPI, judul);
        self.isi.set_fill_gray(0.0);
        for b in baris(nilai, 38) {
            self.tulis(BIASA, 11.0, TEPI + 110.0, &b);
            self.y -= 15.0;
        }
        self.y -= 7.0;
    }
}

pub fn pdf(k: &Kuitansi) -> Vec<u8> {
    let nomor = nomor_kuitansi(k.nomor);
    let mut h = Halaman {
        isi: Content::new(),
        y: TINGGI - 56.0,
    };
    for b in baris(k.organisasi, 34) {
        h.tulis(TEBAL, 14.0, TEPI, &b);
        h.y -= 18.0;
    }
    h.y -= 14.0;
    h.tulis(TEBAL, 20.0, TEPI, "KUITANSI");
    h.y -= 17.0;
    h.tulis(BIASA, 11.0, TEPI, &format!("Nomor {nomor}"));
    h.y -= 14.0;
    if let Some(alasan) = k.batal {
        h.y -= 14.0;
        h.isi.set_fill_rgb(0.71, 0.18, 0.11);
        h.tulis(TEBAL, 18.0, TEPI, "DIBATALKAN");
        h.y -= 16.0;
        for b in baris(&format!("Alasan: {alasan}"), 58) {
            h.tulis(BIASA, 10.0, TEPI, &b);
            h.y -= 13.0;
        }
        h.isi.set_fill_gray(0.0);
    }
    h.garis();
    h.y -= 24.0;
    h.data("Diterima dari", k.penghuni);
    h.data("Untuk", &format!("Pembayaran kos, kamar {}", k.kamar));
    h.data("Properti", k.properti);
    h.data("Tanggal bayar", &tanggal(k.tanggal));
    h.data("Cara bayar", k.metode);
    h.data("Dicatat oleh", k.pencatat);
    h.data("Terbilang", &format!("{} rupiah", terbilang(k.jumlah)));
    if k.dikembalikan > 0 {
        h.data("Dikembalikan", &rupiah(k.dikembalikan));
    }
    h.garis();
    h.y -= 30.0;
    h.tulis(TEBAL, 20.0, TEPI, &rupiah(k.jumlah));
    h.y = 40.0;
    h.isi.set_fill_gray(0.35);
    h.tulis(
        BIASA,
        8.0,
        TEPI,
        "Dibuat otomatis oleh Tom Kos dan sah tanpa tanda tangan.",
    );

    let [katalog, daftar, halaman, isi, biasa, tebal, info] = [1, 2, 3, 4, 5, 6, 7].map(Ref::new);
    let mut pdf = Pdf::new();
    pdf.catalog(katalog).pages(daftar).lang(TextStr("id-ID"));
    pdf.pages(daftar).kids([halaman]).count(1);
    let mut p = pdf.page(halaman);
    p.media_box(Rect::new(0.0, 0.0, LEBAR, TINGGI));
    p.parent(daftar);
    p.contents(isi);
    p.resources().fonts().pair(BIASA, biasa).pair(TEBAL, tebal);
    p.finish();
    for (id, nama) in [(biasa, &b"Helvetica"[..]), (tebal, &b"Helvetica-Bold"[..])] {
        pdf.type1_font(id)
            .base_font(Name(nama))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    pdf.stream(isi, &h.isi.finish());
    pdf.document_info(info)
        .title(TextStr(&format!("Kuitansi {nomor}")));
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn contoh<'a>(penghuni: &'a str, batal: Option<&'a str>) -> Kuitansi<'a> {
        Kuitansi {
            nomor: 12,
            organisasi: "Kos Melati",
            properti: "Melati 1",
            kamar: "101",
            penghuni,
            jumlah: 1_516_129,
            tanggal: date(2026, 12, 26),
            metode: "Tunai",
            pencatat: "Pak Budi",
            dikembalikan: 0,
            batal,
        }
    }

    fn memuat(pdf: &[u8], teks: &str) -> bool {
        pdf.windows(teks.len()).any(|w| w == teks.as_bytes())
    }

    #[test]
    fn isi_kuitansi_lengkap() {
        let p = pdf(&contoh("Sari (Dewi)", None));
        assert!(p.starts_with(b"%PDF-"));
        for teks in [
            "KW-00012",
            "Kos Melati",
            "Rp1.516.129",
            "26 Desember 2026",
            "satu juta lima ratus enam belas ribu",
            "Tunai",
        ] {
            assert!(memuat(&p, teks), "{teks}");
        }
        assert!(!memuat(&p, "DIBATALKAN") && !memuat(&p, "Dikembalikan"));
        let sebagian = Kuitansi {
            dikembalikan: 250_000,
            ..contoh("Sari", None)
        };
        assert!(memuat(&pdf(&sebagian), "Rp250.000"));
    }

    #[test]
    fn yang_batal_diberi_tanda() {
        assert!(memuat(
            &pdf(&contoh("Sari", Some("Salah catat"))),
            "DIBATALKAN"
        ));
    }

    #[test]
    fn teks_panjang_dan_aksara_lain_tetap_aman() {
        assert_eq!(latin("Édouard 王"), b"\xc9douard ?");
        assert_eq!(baris("satu dua tiga", 8), ["satu dua", "tiga"]);
        assert_eq!(baris("abcdefgh", 3), ["abc", "def", "gh"]);
        pdf(&contoh(&"W".repeat(100), Some(&"x".repeat(200))));
    }

    #[test]
    fn angka_diberi_titik() {
        assert_eq!(rupiah(0), "Rp0");
        assert_eq!(rupiah(999), "Rp999");
        assert_eq!(rupiah(1_000_000), "Rp1.000.000");
    }
}
