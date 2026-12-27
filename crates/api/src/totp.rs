//! Kode enam angka dari aplikasi autentikator (RFC 6238, dengan HMAC-SHA-1,
//! yaitu satu-satunya bentuk yang didukung semua aplikasi).

use ring::hmac;

pub const PANJANG_RAHASIA: usize = 20;
const DETIK: i64 = 30;

/// Nomor urut kode pada detik ini.
pub fn langkah(detik: i64) -> i64 {
    detik.div_euclid(DETIK)
}

pub fn kode(rahasia: &[u8], langkah: i64) -> String {
    let kunci = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, rahasia);
    let tanda = hmac::sign(&kunci, &langkah.to_be_bytes());
    let isi = tanda.as_ref();
    let mulai = usize::from(isi.last().copied().unwrap_or(0) & 0x0f);
    let angka = isi
        .iter()
        .skip(mulai)
        .take(4)
        .fold(0u32, |n, b| (n << 8) | u32::from(*b))
        & 0x7fff_ffff;
    format!("{:06}", angka % 1_000_000)
}

/// Langkah yang cocok dengan kode ini. Jam HP boleh meleset setengah menit.
pub fn cocok(rahasia: &[u8], teks: &str, detik: i64) -> Option<i64> {
    use subtle::ConstantTimeEq;
    let kini = langkah(detik);
    (kini - 1..=kini + 1).find(|l| kode(rahasia, *l).as_bytes().ct_eq(teks.as_bytes()).into())
}

/// Base32 tanpa `=`, seperti yang diketik di aplikasi autentikator.
pub fn base32(isi: &[u8]) -> String {
    const HURUF: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    isi.chunks(5)
        .flat_map(|potong| {
            let mut lima = [0u8; 8];
            lima[3..3 + potong.len()].copy_from_slice(potong);
            let angka = u64::from_be_bytes(lima);
            let banyak = (potong.len() * 8).div_ceil(5);
            (0..banyak).map(move |i| char::from(HURUF[(angka >> (35 - 5 * i) & 31) as usize]))
        })
        .collect()
}

/// Alamat di dalam kode QR.
pub fn alamat(rahasia: &[u8], akun: &str) -> String {
    let akun: String = akun
        .bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_') => {
                char::from(b).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect();
    format!(
        "otpauth://totp/Tom%20Kos:{akun}?secret={}&issuer=Tom%20Kos",
        base32(rahasia)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAHASIA: &[u8] = b"12345678901234567890";

    /// Contoh dari RFC 6238 lampiran B, enam angka terakhirnya.
    #[test]
    fn kode_sama_dengan_contoh_di_standar() {
        for (detik, harapan) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(kode(RAHASIA, langkah(detik)), harapan);
        }
    }

    #[test]
    fn jam_boleh_meleset_satu_langkah_saja() {
        let detik = 1_111_111_111;
        let l = langkah(detik);
        for geser in -1..=1 {
            let k = kode(RAHASIA, l + geser);
            assert_eq!(cocok(RAHASIA, &k, detik), Some(l + geser));
        }
        for salah in [kode(RAHASIA, l + 2), kode(RAHASIA, l - 2), String::new()] {
            assert_eq!(cocok(RAHASIA, &salah, detik), None);
        }
    }

    #[test]
    fn rahasia_ditulis_dalam_base32() {
        // RFC 4648 bagian 10.
        for (isi, harapan) in [("f", "MY"), ("fo", "MZXQ"), ("foobar", "MZXW6YTBOI")] {
            assert_eq!(base32(isi.as_bytes()), harapan);
        }
        assert_eq!(base32(RAHASIA), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            alamat(b"f", "+62812@a.id"),
            "otpauth://totp/Tom%20Kos:%2B62812%40a.id?secret=MY&issuer=Tom%20Kos"
        );
    }
}
