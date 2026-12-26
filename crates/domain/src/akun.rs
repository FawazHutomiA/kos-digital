//! Aturan isian akun dan siapa boleh mengundang siapa.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peran {
    Owner,
    Penjaga,
    Penghuni,
}

impl Peran {
    pub const SEMUA: [Self; 3] = [Self::Owner, Self::Penjaga, Self::Penghuni];

    pub fn teks(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Penjaga => "penjaga",
            Self::Penghuni => "penghuni",
        }
    }

    pub fn dari_teks(teks: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|p| p.teks() == teks)
    }

    pub fn boleh_mengundang(self, calon: Self) -> bool {
        match self {
            Self::Owner => true,
            Self::Penjaga => calon == Self::Penghuni,
            Self::Penghuni => false,
        }
    }
}

/// Nama pengguna untuk masuk, dalam satu bentuk baku.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identitas {
    Email(String),
    /// Selalu diawali +62.
    NomorHp(String),
}

impl Identitas {
    pub fn baca(teks: &str) -> Option<Self> {
        if teks.contains('@') {
            baca_email(teks).map(Self::Email)
        } else {
            baca_nomor_hp(teks).map(Self::NomorHp)
        }
    }

    pub fn teks(&self) -> &str {
        match self {
            Self::Email(t) | Self::NomorHp(t) => t,
        }
    }

    pub fn email(&self) -> Option<&str> {
        match self {
            Self::Email(t) => Some(t),
            Self::NomorHp(_) => None,
        }
    }

    pub fn nomor_hp(&self) -> Option<&str> {
        match self {
            Self::NomorHp(t) => Some(t),
            Self::Email(_) => None,
        }
    }
}

fn baca_email(teks: &str) -> Option<String> {
    let email = teks.trim().to_lowercase();
    let (nama, domain) = email.split_once('@')?;
    let sah = email.len() <= 254
        && !nama.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|b| !b.is_empty())
        && !email.chars().any(|h| h.is_whitespace() || h.is_control());
    sah.then_some(email)
}

/// Nomor ponsel Indonesia. 0812…, 62812…, dan +62 812-… dianggap sama.
fn baca_nomor_hp(teks: &str) -> Option<String> {
    let rapat: String = teks
        .chars()
        .filter(|h| !h.is_whitespace() && !matches!(h, '-' | '.' | '(' | ')'))
        .collect();
    let inti = ["+62", "62", "0"]
        .iter()
        .find_map(|awalan| rapat.strip_prefix(awalan))?;
    let sah = inti.starts_with('8')
        && (9..=12).contains(&inti.len())
        && inti.bytes().all(|b| b.is_ascii_digit());
    sah.then(|| format!("+62{inti}"))
}

/// Nama orang, organisasi, atau properti: 1–100 huruf setelah dirapikan.
pub fn baca_nama(teks: &str) -> Option<String> {
    let nama = teks.split_whitespace().collect::<Vec<_>>().join(" ");
    let sah = (1..=100).contains(&nama.chars().count()) && !nama.chars().any(char::is_control);
    sah.then_some(nama)
}

/// Panjang lebih berpengaruh daripada kewajiban simbol. Batas atas mencegah
/// kiriman raksasa membebani server.
pub fn kata_sandi_sah(teks: &str) -> bool {
    (10..=128).contains(&teks.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn penulisan_nomor_hp_yang_berbeda_menjadi_satu_akun() {
        for teks in [
            "081234567890",
            "6281234567890",
            "+62 812-3456-7890",
            " (0812) 3456.7890 ",
        ] {
            let hasil = Identitas::baca(teks);
            assert_eq!(
                hasil,
                Some(Identitas::NomorHp("+6281234567890".into())),
                "{teks}"
            );
        }
        for teks in [
            "",
            "0812",
            "0217654321",
            "08123456789012",
            "0812345678a",
            "812345678901",
        ] {
            assert_eq!(Identitas::baca(teks), None, "{teks}");
        }
    }

    #[test]
    fn email_dirapikan_dan_yang_rusak_ditolak() {
        assert_eq!(
            Identitas::baca(" Budi@Kos.CO.id "),
            Some(Identitas::Email("budi@kos.co.id".into()))
        );
        for teks in [
            "@kos.id",
            "budi@",
            "budi@kos",
            "b@kos..id",
            "a@b@c.id",
            "bu di@kos.id",
        ] {
            assert_eq!(Identitas::baca(teks), None, "{teks}");
        }
    }

    #[test]
    fn nama_dan_kata_sandi_punya_batas() {
        assert_eq!(baca_nama("  Kos   Melati "), Some("Kos Melati".into()));
        assert_eq!(baca_nama("   "), None);
        assert_eq!(baca_nama(&"a".repeat(101)), None);
        assert!(!kata_sandi_sah("sembilan9"));
        assert!(kata_sandi_sah("sepuluh-10"));
        assert!(!kata_sandi_sah(&"a".repeat(129)));
    }

    #[test]
    fn hanya_owner_yang_mengundang_semua_peran() {
        let boleh = |p: Peran| Peran::SEMUA.map(|calon| p.boleh_mengundang(calon));
        assert_eq!(boleh(Peran::Owner), [true, true, true]);
        assert_eq!(boleh(Peran::Penjaga), [false, false, true]);
        assert_eq!(boleh(Peran::Penghuni), [false, false, false]);
        assert_eq!(Peran::dari_teks("admin"), None);
    }
}
