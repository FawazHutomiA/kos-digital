//! Harga resmi per sejuta token, dibaca 27 Desember 2026.

use jiff::civil::{Date, date};

use crate::Token;

/// Dolar per sejuta token dikali seribu: masuk, cache, keluar. Satu token
/// menghabiskan sepersemiliar dolar sebanyak angka ini.
fn tarif(model: &str, tanggal: Date) -> Option<[i64; 3]> {
    Some(match model {
        "gemini-3.8-flash" | "gemini-3.6-flash" if tanggal < date(2027, 1, 1) => [750, 75, 3750],
        "gemini-3.8-flash" | "gemini-3.6-flash" => [1500, 150, 7500],
        "gemini-3.5-flash-lite" => [300, 30, 2500],
        "gemini-3.1-flash-lite" => [250, 25, 1500],
        "gemini-4-carbon" => [4000, 200, 20_000],
        "gemini-4-neon" => [3000, 150, 15_000],
        _ => return None,
    })
}

/// Sepersemiliar dolar. Kosong bila harga modelnya belum dicatat di sini.
pub fn biaya(model: &str, t: Token, tanggal: Date) -> Option<i64> {
    let [masuk, cache, keluar] = tarif(model, tanggal)?;
    Some((t.masuk - t.cache).max(0) * masuk + t.cache * cache + t.keluar * keluar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harga_mengikuti_tanggalnya() {
        let t = Token {
            masuk: 1_000_000,
            cache: 0,
            keluar: 100_000,
        };
        let model = "gemini-3.8-flash";
        assert_eq!(biaya(model, t, date(2026, 12, 31)), Some(1_125_000_000));
        assert_eq!(biaya(model, t, date(2027, 1, 1)), Some(2_250_000_000));
        assert_eq!(biaya("entah", t, date(2027, 1, 1)), None);
    }

    #[test]
    fn token_dari_cache_lebih_murah() {
        let t = Token {
            masuk: 1000,
            cache: 800,
            keluar: 0,
        };
        assert_eq!(
            biaya("gemini-3.5-flash-lite", t, date(2027, 1, 1)),
            Some(200 * 300 + 800 * 30)
        );
    }
}
