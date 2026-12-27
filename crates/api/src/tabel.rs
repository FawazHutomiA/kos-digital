//! Membaca dan menulis tabel: CSV dan Excel.

use std::io::{Cursor, Read, copy, sink};

use calamine::{DataRef, Reader, SheetVisible, Xlsx};
use jiff::civil::Date;
use kos_domain::impor::Sel;
use zip::ZipArchive;

/// Baris yang dibaca dari satu file, termasuk judul dan baris kosong.
pub const BATAS_BARIS: usize = 1_000;
const BATAS_KOLOM: usize = 60;
/// Excel berupa zip. File kecil bisa mengembang menjadi sangat besar.
const BATAS_ISI: u64 = 20 * 1024 * 1024;

/// Letak di daftar ini sama dengan nomor baris di lembar kerja, dikurangi satu.
pub type Tabel = Vec<Vec<Sel>>;

/// Baca CSV atau XLSX. Jenisnya dilihat dari isinya, bukan dari namanya.
pub fn baca(isi: &[u8]) -> Result<Tabel, &'static str> {
    let tabel = match isi {
        [b'P', b'K', 3, 4, ..] => baca_excel(isi)?,
        // Excel lama, atau Excel yang dikunci kata sandi.
        [0xd0, 0xcf, 0x11, 0xe0, ..] => {
            return Err(
                "File Excel ini format lama atau dikunci kata sandi. Simpan sebagai .xlsx tanpa kata sandi.",
            );
        }
        _ => baca_csv(&teks_csv(isi)?),
    };
    if tabel.len() > BATAS_BARIS {
        return Err("File ini lebih dari 1.000 baris. Bagi menjadi beberapa file.");
    }
    Ok(tabel)
}

const RUSAK: &str = "File ini tidak bisa dibaca. Pakai file .xlsx atau .csv.";

fn baca_excel(isi: &[u8]) -> Result<Tabel, &'static str> {
    let mut zip = ZipArchive::new(Cursor::new(isi)).map_err(|_| RUSAK)?;
    if zip.len() > 500 {
        return Err(RUSAK);
    }
    // Ukuran yang tertulis di zip bisa dipalsukan, jadi isinya benar-benar dihitung.
    let mut sisa = BATAS_ISI;
    for i in 0..zip.len() {
        let bagian = zip.by_index(i).map_err(|_| RUSAK)?;
        let terbaca = copy(&mut bagian.take(sisa), &mut sink()).map_err(|_| RUSAK)?;
        sisa -= terbaca;
        if sisa == 0 {
            return Err(
                "Isi file Excel ini terlalu besar. Hapus gambar dan lembar yang tidak dipakai.",
            );
        }
    }
    let mut buku = Xlsx::new(Cursor::new(isi)).map_err(|_| RUSAK)?;
    let nama = buku
        .sheets_metadata()
        .iter()
        .find(|s| s.visible == SheetVisible::Visible)
        .map(|s| s.name.clone())
        .ok_or(RUSAK)?;
    let mut sel = buku.worksheet_cells_reader(&nama).map_err(|_| RUSAK)?;
    let mut tabel = Tabel::new();
    while let Some(c) = sel.next_cell().map_err(|_| RUSAK)? {
        let (baris, kolom) = c.get_position();
        let (baris, kolom) = (baris as usize, kolom as usize);
        let isi = isi_sel(c.get_value());
        // Sel kosong yang hanya diberi warna sering ada sampai baris terakhir Excel.
        if isi.kosong() || kolom >= BATAS_KOLOM {
            continue;
        }
        if baris > BATAS_BARIS {
            return Err("File ini lebih dari 1.000 baris. Bagi menjadi beberapa file.");
        }
        if tabel.len() <= baris {
            tabel.resize(baris + 1, Vec::new());
        }
        if let Some(b) = tabel.get_mut(baris) {
            if b.len() <= kolom {
                b.resize(kolom + 1, Sel::Teks(String::new()));
            }
            b[kolom] = isi;
        }
    }
    Ok(tabel)
}

fn isi_sel(isi: &DataRef<'_>) -> Sel {
    match isi {
        DataRef::Int(a) => Sel::Angka(*a as f64),
        DataRef::Float(a) => Sel::Angka(*a),
        DataRef::DateTime(t) if t.is_datetime() => {
            let (tahun, bulan, hari, ..) = t.to_ymd_hms_milli();
            let tanggal = i16::try_from(tahun).ok().and_then(|tahun| {
                Date::new(tahun, bulan.try_into().ok()?, hari.try_into().ok()?).ok()
            });
            tanggal.map_or(Sel::Angka(t.as_f64()), Sel::Tanggal)
        }
        DataRef::DateTime(t) => Sel::Angka(t.as_f64()),
        DataRef::String(t) => Sel::Teks(t.clone()),
        DataRef::SharedString(t) => Sel::Teks((*t).to_owned()),
        DataRef::DateTimeIso(t) => Sel::Teks(t.get(..10).unwrap_or(t).to_owned()),
        DataRef::DurationIso(t) => Sel::Teks(t.clone()),
        DataRef::Bool(b) => Sel::Teks(if *b { "ya" } else { "tidak" }.to_owned()),
        // Rumus yang gagal tidak boleh terbaca sebagai sel kosong.
        DataRef::Error(e) => Sel::Teks(e.to_string()),
        DataRef::Empty => Sel::Teks(String::new()),
    }
}

/// UTF-8, UTF-16 bertanda, atau tulisan lama Windows.
fn teks_csv(isi: &[u8]) -> Result<String, &'static str> {
    let utf16 = |isi: &[u8], baca: fn([u8; 2]) -> u16| {
        let kode: Vec<u16> = isi.as_chunks().0.iter().map(|b| baca(*b)).collect();
        String::from_utf16_lossy(&kode)
    };
    let teks = match isi {
        [0xff, 0xfe, sisa @ ..] => utf16(sisa, u16::from_le_bytes),
        [0xfe, 0xff, sisa @ ..] => utf16(sisa, u16::from_be_bytes),
        _ => {
            let isi = isi.strip_prefix(b"\xef\xbb\xbf").unwrap_or(isi);
            match std::str::from_utf8(isi) {
                Ok(t) => t.to_owned(),
                Err(_) => isi.iter().map(|b| char::from(*b)).collect(),
            }
        }
    };
    // Gambar, PDF, dan berkas lain hampir selalu memuat karakter ini.
    if teks.contains('\0') || teks.starts_with("%PDF") {
        return Err(RUSAK);
    }
    Ok(teks)
}

fn baca_csv(teks: &str) -> Tabel {
    // Excel berbahasa Indonesia memakai titik koma, yang lain koma atau tab.
    let mut baris = teks.lines().filter(|b| !b.trim().is_empty());
    let judul = baris.next().unwrap_or_default();
    let pemisah = [';', ',', '\t']
        .into_iter()
        .max_by_key(|p| judul.matches(*p).count())
        .unwrap_or(';');
    let mut tabel = Tabel::new();
    let (mut kolom, mut isi, mut dikutip) = (Vec::new(), String::new(), false);
    let mut huruf = teks.chars().peekable();
    while let Some(h) = huruf.next() {
        match h {
            '"' if dikutip && huruf.peek() == Some(&'"') => {
                huruf.next();
                isi.push('"');
            }
            '"' if dikutip => dikutip = false,
            '"' if isi.is_empty() => dikutip = true,
            h if dikutip => isi.push(h),
            '\r' | '\n' => {
                if h == '\r' && huruf.peek() == Some(&'\n') {
                    huruf.next();
                }
                kolom.push(Sel::Teks(std::mem::take(&mut isi)));
                tabel.push(std::mem::take(&mut kolom));
                if tabel.len() > BATAS_BARIS {
                    return tabel;
                }
            }
            h if h == pemisah => kolom.push(Sel::Teks(std::mem::take(&mut isi))),
            h => isi.push(h),
        }
    }
    if !isi.is_empty() || !kolom.is_empty() {
        kolom.push(Sel::Teks(isi));
        tabel.push(kolom);
    }
    tabel
}

// ── Menulis ─────────────────────────────────────────────────────────────────

/// Satu sel CSV yang akan ditulis.
pub enum Tulis {
    Teks(String),
    Angka(i64),
    Tanggal(Date),
    Kosong,
}

impl From<&str> for Tulis {
    fn from(t: &str) -> Self {
        Self::Teks(t.to_owned())
    }
}

impl From<String> for Tulis {
    fn from(t: String) -> Self {
        Self::Teks(t)
    }
}

impl From<i64> for Tulis {
    fn from(a: i64) -> Self {
        Self::Angka(a)
    }
}

impl From<Date> for Tulis {
    fn from(t: Date) -> Self {
        Self::Tanggal(t)
    }
}

impl<T: Into<Self>> From<Option<T>> for Tulis {
    fn from(isi: Option<T>) -> Self {
        isi.map_or(Self::Kosong, Into::into)
    }
}

/// CSV yang langsung terbuka rapi di Excel berbahasa Indonesia dan Google Sheets.
pub fn tulis(judul: &[&str], baris: impl IntoIterator<Item = Vec<Tulis>>) -> Vec<u8> {
    let mut hasil = String::from("\u{feff}");
    let judul = judul.iter().map(|j| (*j).into()).collect();
    for b in std::iter::once(judul).chain(baris) {
        for (i, sel) in b.iter().enumerate() {
            if i > 0 {
                hasil.push(';');
            }
            match sel {
                Tulis::Teks(t) => hasil.push_str(&aman(t)),
                Tulis::Angka(a) => hasil.push_str(&a.to_string()),
                Tulis::Tanggal(t) => hasil.push_str(&t.to_string()),
                Tulis::Kosong => {}
            }
        }
        hasil.push_str("\r\n");
    }
    hasil.into_bytes()
}

/// Teks buatan pengguna tidak boleh dijalankan lembar kerja sebagai rumus.
fn aman(teks: &str) -> String {
    let rumus =
        teks.trim_start().starts_with(['=', '+', '-', '@']) || teks.starts_with(['\t', '\r']);
    let teks = if rumus {
        format!("'{teks}")
    } else {
        teks.to_owned()
    };
    if teks.contains([';', ',', '"', '\n', '\r', '\t']) {
        format!("\"{}\"", teks.replace('"', "\"\""))
    } else {
        teks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teks(tabel: Tabel) -> Vec<Vec<String>> {
        tabel
            .iter()
            .map(|b| b.iter().map(Sel::teks).collect())
            .collect()
    }

    #[test]
    fn csv_dengan_pemisah_dan_kutipan_apa_pun() {
        let harap = vec![
            vec!["Nomor", "Nama"],
            vec!["101", "Sari; \"Ani\"\nDewi"],
            vec![""],
            vec!["102", "Budi"],
        ];
        for isi in [
            "Nomor;Nama\r\n101;\"Sari; \"\"Ani\"\"\nDewi\"\r\n\r\n102;Budi\r\n",
            "\u{feff}Nomor,Nama\n101,\"Sari; \"\"Ani\"\"\nDewi\"\n\n102,Budi",
            "Nomor\tNama\r101\t\"Sari; \"\"Ani\"\"\nDewi\"\r\r102\tBudi",
        ] {
            assert_eq!(teks(baca(isi.as_bytes()).expect("CSV")), harap);
        }
    }

    #[test]
    fn huruf_lama_dan_utf16_terbaca() {
        assert_eq!(teks(baca(b"Nama\nRen\xe9").expect("lama"))[1][0], "René");
        let mut isi = vec![0xff, 0xfe];
        isi.extend(
            "Nama\tHP\nRené\t1"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        assert_eq!(teks(baca(&isi).expect("UTF-16"))[1], ["René", "1"]);
    }

    #[test]
    fn berkas_lain_ditolak() {
        for isi in [
            &b"%PDF-1.7 abc"[..],
            b"\x89PNG\r\n\x1a\n\0\0\0",
            b"PK\x03\x04rusak",
            b"\xd0\xcf\x11\xe0lama",
        ] {
            assert!(baca(isi).is_err());
        }
        assert!(baca("a\n".repeat(BATAS_BARIS + 1).as_bytes()).is_err());
    }

    /// XLSX terkecil dengan satu lembar.
    fn xlsx(lembar: &str) -> Vec<u8> {
        use std::io::Write;
        const UTAMA: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        const HUBUNGAN: &str =
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const PAKET: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
        let bagian = [
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{PAKET}"><Relationship Id="r1" Type="{HUBUNGAN}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/workbook.xml",
                format!(
                    r#"<workbook xmlns="{UTAMA}" xmlns:r="{HUBUNGAN}"><sheets><sheet name="Data" sheetId="1" r:id="r1"/></sheets></workbook>"#
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                format!(
                    r#"<Relationships xmlns="{PAKET}"><Relationship Id="r1" Type="{HUBUNGAN}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="{HUBUNGAN}/styles" Target="styles.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/styles.xml",
                format!(
                    r#"<styleSheet xmlns="{UTAMA}"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#
                ),
            ),
            (
                "xl/worksheets/sheet1.xml",
                format!(
                    r#"<worksheet xmlns="{UTAMA}"><sheetData>{lembar}</sheetData></worksheet>"#
                ),
            ),
        ];
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (nama, isi) in bagian {
            zip.start_file(nama, zip::write::SimpleFileOptions::default())
                .expect("bagian");
            zip.write_all(isi.as_bytes()).expect("isi");
        }
        zip.finish().expect("zip").into_inner()
    }

    #[test]
    fn excel_dengan_angka_dan_tanggal() {
        let isi = xlsx(
            r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Nomor</t></is></c></row>
               <row r="3"><c r="A3"><v>101</v></c><c r="C3" s="1"><v>46032</v></c></row>
               <row r="1048576"><c r="A1048576" s="1"/></row>"#,
        );
        let tabel = baca(&isi).expect("terbaca");
        assert_eq!(tabel.len(), 3);
        assert_eq!(tabel[2][0].teks(), "101");
        assert_eq!(tabel[2][2], Sel::Tanggal(jiff::civil::date(2026, 1, 10)));
    }

    #[test]
    fn excel_yang_membengkak_ditolak() {
        let banyak = format!("<row r=\"1\">{}</row>", " ".repeat(BATAS_ISI as usize));
        let isi = xlsx(&banyak);
        assert!(isi.len() < 1024 * 1024);
        assert!(baca(&isi).is_err());
        let jauh = r#"<row r="5000"><c r="A5000"><v>1</v></c></row>"#;
        assert!(baca(&xlsx(jauh)).is_err());
    }

    #[test]
    fn teks_pengguna_tidak_menjadi_rumus() {
        let isi = tulis(
            &["Nama", "Jumlah"],
            [
                vec!["=HYPERLINK(\"x\")".into(), (-5).into()],
                vec![" +62; 1".into(), None::<i64>.into()],
            ],
        );
        assert_eq!(
            String::from_utf8(isi).expect("UTF-8"),
            "\u{feff}Nama;Jumlah\r\n\"'=HYPERLINK(\"\"x\"\")\";-5\r\n\"' +62; 1\";\r\n"
        );
    }
}
