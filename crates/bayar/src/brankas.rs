//! Enkripsi AES-256-GCM untuk kunci yang harus bisa dibaca lagi.

use anyhow::{Context, anyhow, ensure};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};

pub struct Brankas(LessSafeKey);

impl Brankas {
    pub fn baru(heksa: &str) -> anyhow::Result<Self> {
        let sah = heksa.len() == 64 && heksa.bytes().all(|b| b.is_ascii_hexdigit());
        ensure!(
            sah,
            "KUNCI_PEMBAYARAN harus 64 angka heksadesimal, buat dengan: openssl rand -hex 32"
        );
        let kunci: Vec<u8> = (0..32)
            .map(|i| u8::from_str_radix(&heksa[i * 2..i * 2 + 2], 16))
            .collect::<Result<_, _>>()?;
        let kunci = UnboundKey::new(&AES_256_GCM, &kunci)
            .map_err(|_| anyhow!("kunci pembayaran tidak bisa dipakai"))?;
        Ok(Self(LessSafeKey::new(kunci)))
    }

    pub fn tutup(&self, isi: &[u8], terikat: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut acak = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut acak)
            .map_err(|_| anyhow!("sumber acak gagal"))?;
        let mut rapat = isi.to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(acak),
                Aad::from(terikat),
                &mut rapat,
            )
            .map_err(|_| anyhow!("enkripsi gagal"))?;
        Ok([&acak[..], &rapat].concat())
    }

    pub fn buka(&self, rapat: &[u8], terikat: &[u8]) -> anyhow::Result<Vec<u8>> {
        let (acak, isi) = rapat.split_at_checked(NONCE_LEN).context("isi terpotong")?;
        let acak = Nonce::try_assume_unique_for_key(acak).map_err(|_| anyhow!("isi rusak"))?;
        let mut isi = isi.to_vec();
        let buka = self
            .0
            .open_in_place(acak, Aad::from(terikat), &mut isi)
            .map_err(|_| anyhow!("KUNCI_PEMBAYARAN bukan yang dipakai saat menyimpan"))?;
        Ok(buka.to_vec())
    }
}
