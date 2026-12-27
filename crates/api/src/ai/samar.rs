//! Data pribadi diganti sebutan sebelum meninggalkan server.

/// Kata yang juga dipakai sebagai nama orang. Hanya disamarkan bila nama lengkapnya disebut.
const KATA_UMUM: &[&str] = &[
    "bulan", "bintang", "surya", "cahaya", "hari", "minggu", "senin", "april", "agustus", "mawar",
    "melati", "kamar", "bersih", "indah", "baru", "putih", "satu", "dua", "tiga", "empat", "lima",
    "utama", "mulia", "jaya", "harga", "tagihan", "siapa", "berapa", "kapan", "bapak", "yang",
];

#[derive(Default)]
pub struct Samar {
    /// Nama dalam huruf kecil dan sebutannya, dari yang paling panjang.
    nama: Vec<(String, String)>,
    /// Satu kata dari nama itu. Hanya cocok bila ditulis dengan huruf besar.
    kata: Vec<(String, String)>,
}

impl Samar {
    pub fn tambah(&mut self, nama: &str, sebutan: &str) {
        let nama = nama.trim().to_lowercase();
        if nama.chars().count() < 2 || self.nama.iter().any(|(n, _)| *n == nama) {
            return;
        }
        for kata in nama.split_whitespace() {
            if kata.chars().count() >= 4
                && !KATA_UMUM.contains(&kata)
                && !self.kata.iter().any(|(k, _)| k == kata)
            {
                self.kata.push((kata.to_owned(), sebutan.to_owned()));
            }
        }
        self.nama.push((nama, sebutan.to_owned()));
        self.nama
            .sort_by_key(|(n, _)| std::cmp::Reverse(n.chars().count()));
    }

    pub fn teks(&self, isi: &str) -> String {
        let huruf: Vec<char> = isi.chars().collect();
        let mut hasil = String::with_capacity(isi.len());
        let mut i = 0;
        while i < huruf.len() {
            let awal_kata = i == 0 || !huruf[i - 1].is_alphanumeric();
            if awal_kata {
                if let Some((panjang, ganti)) = self.cocok(&huruf[i..]) {
                    hasil.push_str(ganti);
                    i += panjang;
                    continue;
                }
                if let Some((panjang, ganti)) = kontak(&huruf[i..]) {
                    hasil.push_str(ganti);
                    i += panjang;
                    continue;
                }
            }
            hasil.push(huruf[i]);
            i += 1;
        }
        hasil
    }

    fn cocok(&self, sisa: &[char]) -> Option<(usize, &str)> {
        let sama = |nama: &str| {
            let mut n = 0;
            for c in nama.chars() {
                if !sisa.get(n)?.to_lowercase().eq(c.to_lowercase()) {
                    return None;
                }
                n += 1;
            }
            // "Sari" tidak boleh cocok di tengah kata "sarimbit".
            sisa.get(n)
                .is_none_or(|c| !c.is_alphanumeric())
                .then_some(n)
        };
        let penuh = self
            .nama
            .iter()
            .filter(|(nama, _)| nama.contains(' ') || sisa[0].is_uppercase() || !umum(nama))
            .find_map(|(nama, s)| Some((sama(nama)?, s.as_str())));
        penuh.or_else(|| {
            self.kata
                .iter()
                .filter(|_| sisa[0].is_uppercase())
                .find_map(|(kata, s)| Some((sama(kata)?, s.as_str())))
        })
    }
}

fn umum(nama: &str) -> bool {
    KATA_UMUM.contains(&nama) || nama.chars().count() < 4
}

/// Email, nomor HP, nomor rekening, dan NIK. Nominal rupiah dibiarkan.
fn kontak(sisa: &[char]) -> Option<(usize, &'static str)> {
    let kata = sisa.iter().take_while(|c| !c.is_whitespace()).count();
    let isi = &sisa[..kata];
    if let Some(at) = isi.iter().position(|c| *c == '@')
        && at > 0
        && isi[at + 1..].contains(&'.')
    {
        return Some((kata, "[email]"));
    }
    if !(sisa[0].is_ascii_digit() || sisa[0] == '+') {
        return None;
    }
    let mut panjang = 0;
    let mut angka = 0;
    for (n, c) in sisa.iter().enumerate() {
        if c.is_ascii_digit() {
            angka += 1;
            panjang = n + 1;
        } else if !matches!(c, '+' | '-' | '.' | ' ' | '(' | ')') || n > panjang + 1 {
            break;
        }
    }
    let teks: String = sisa[..panjang].iter().collect();
    // 1.500.000.000 adalah uang, 0812.3456.7890 bukan.
    let ribuan = teks.contains('.')
        && teks
            .split('.')
            .enumerate()
            .all(|(n, k)| (n == 0 || k.len() == 3) && k.chars().all(|c| c.is_ascii_digit()))
        && !teks.starts_with('0');
    // Tanggal seperti 2026-12-27 hanya 8 angka.
    (angka >= 9 && !ribuan).then_some((panjang, "[nomor]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samar() -> Samar {
        let mut s = Samar::default();
        s.tambah("Sari Dewi", "penghuni kamar 102");
        s.tambah("Bulan", "penghuni kamar 103");
        s.tambah("Budi", "penghuni kamar 104");
        s
    }

    #[test]
    fn nama_diganti_sebutan() {
        let s = samar();
        assert_eq!(
            s.teks("Berapa utang Sari?"),
            "Berapa utang penghuni kamar 102?"
        );
        assert_eq!(s.teks("sari dewi nunggak"), "penghuni kamar 102 nunggak");
        assert_eq!(
            s.teks("budi dan BUDI"),
            "penghuni kamar 104 dan penghuni kamar 104"
        );
        assert_eq!(s.teks("Sarimbit Budiman"), "Sarimbit Budiman");
    }

    #[test]
    fn kata_sehari_hari_tidak_ikut_diganti() {
        let s = samar();
        assert_eq!(s.teks("laba bulan ini"), "laba bulan ini");
        assert_eq!(s.teks("Laba bulan Desember"), "Laba bulan Desember");
    }

    #[test]
    fn kontak_disembunyikan_dan_nominal_dibiarkan() {
        let s = samar();
        assert_eq!(s.teks("HP 0812-3456 7890, ya"), "HP [nomor], ya");
        assert_eq!(s.teks("+62 812.3456.7890"), "[nomor]");
        assert_eq!(
            s.teks("BCA 1234567890 a.n. Budi"),
            "BCA [nomor] a.n. penghuni kamar 104"
        );
        assert_eq!(s.teks("kirim ke a.b@c.id ya"), "kirim ke [email] ya");
        assert_eq!(
            s.teks("Rp1.500.000.000 pada 2026-12-27"),
            "Rp1.500.000.000 pada 2026-12-27"
        );
        assert_eq!(s.teks("1.500.000 dan 250.000"), "1.500.000 dan 250.000");
    }
}
