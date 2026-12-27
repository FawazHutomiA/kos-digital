//! Memeriksa nominal di jawaban AI terhadap data yang diterimanya.

use std::collections::HashSet;

/// Semua bilangan bulat di teks. Titik ribuan dilewati.
fn bilangan(teks: &str) -> HashSet<i64> {
    let mut semua = HashSet::new();
    let huruf: Vec<char> = teks.chars().collect();
    let mut i = 0;
    while i < huruf.len() {
        if !huruf[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let (nilai, panjang) = baca(&huruf[i..]);
        semua.extend(nilai);
        i += panjang;
    }
    semua
}

/// Bilangan di awal teks dan panjangnya.
fn baca(huruf: &[char]) -> (Option<i64>, usize) {
    let mut angka = String::new();
    let mut i = 0;
    while let Some(c) = huruf.get(i) {
        let ribuan = *c == '.'
            && huruf.len() >= i + 4
            && huruf[i + 1..i + 4].iter().all(char::is_ascii_digit)
            && huruf.get(i + 4).is_none_or(|c| !c.is_ascii_digit());
        if c.is_ascii_digit() {
            angka.push(*c);
        } else if !ribuan {
            break;
        }
        i += 1;
    }
    (angka.parse().ok(), i)
}

/// Nominal rupiah di jawaban yang tidak ada di sumbernya.
pub fn asing(jawaban: &str, sumber: &[String]) -> Vec<i64> {
    let ada: HashSet<i64> = sumber.iter().flat_map(|s| bilangan(s)).collect();
    let mut asing = Vec::new();
    for (i, _) in jawaban.match_indices("Rp") {
        let sisa: Vec<char> = jawaban[i + 2..].trim_start().chars().take(40).collect();
        let (nilai, panjang) = baca(&sisa);
        let Some(mut nilai) = nilai else { continue };
        // "Rp1,5 juta" dibaca 1.500.000.
        let mut ke = panjang;
        let mut pecahan = String::new();
        if sisa.get(ke) == Some(&',') {
            pecahan = sisa[ke + 1..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !pecahan.is_empty() {
                ke += 1 + pecahan.len();
            }
        }
        let satuan: String = sisa[ke..]
            .iter()
            .collect::<String>()
            .trim_start()
            .to_lowercase();
        let kali = [
            ("ribu", 3),
            ("rb", 3),
            ("juta", 6),
            ("jt", 6),
            ("miliar", 9),
        ]
        .into_iter()
        .find(|(s, _)| satuan.starts_with(s))
        .map(|(_, n)| n);
        if let Some(nol) = kali {
            pecahan.truncate(nol);
            while pecahan.len() < nol {
                pecahan.push('0');
            }
            nilai = format!("{nilai}{pecahan}").parse().unwrap_or(i64::MAX);
        }
        if !ada.contains(&nilai) && !asing.contains(&nilai) {
            asing.push(nilai);
        }
    }
    asing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nominal_yang_dikarang_ditemukan() {
        let sumber = ["{\"sisa\":1500000,\"denda\":20000}".to_owned()];
        assert!(asing("Sisanya Rp1.500.000, denda Rp 20.000.", &sumber).is_empty());
        assert!(asing("Sekitar Rp1,5 juta dan Rp20 ribu", &sumber).is_empty());
        assert_eq!(asing("Totalnya Rp1.520.000.", &sumber), [1_520_000]);
        assert_eq!(asing("Rp2 juta", &sumber), [2_000_000]);
        assert!(asing("Tidak ada tunggakan.", &sumber).is_empty());
    }

    #[test]
    fn titik_di_akhir_kalimat_bukan_ribuan() {
        assert!(asing("Rp500.000. Lunas.", &["500000".to_owned()]).is_empty());
    }
}
