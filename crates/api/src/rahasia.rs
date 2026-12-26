//! Kata sandi dan token acak.

use std::sync::LazyLock;

use anyhow::{Context, anyhow};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::Galat;

/// Satu hash Argon2id memakai sekitar 19 MB. Tanpa batas, banyak permintaan
/// masuk yang serentak bisa menghabiskan memori server.
static GILIRAN: Semaphore = Semaphore::const_new(4);

async fn berat<T: Send + 'static>(
    kerja: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, Galat> {
    let _giliran = GILIRAN
        .acquire()
        .await
        .map_err(|e| Galat::KataSandi(e.into()))?;
    tokio::task::spawn_blocking(kerja)
        .await
        .map_err(|e| Galat::KataSandi(e.into()))?
        .map_err(Galat::KataSandi)
}

fn hash_sekarang(kata_sandi: &str) -> anyhow::Result<String> {
    let hash: PasswordHash = Argon2::default()
        .hash_password(kata_sandi.as_bytes())
        .map_err(|e| anyhow!("hash gagal: {e}"))?;
    Ok(hash.to_string())
}

pub async fn hash(kata_sandi: String) -> Result<String, Galat> {
    berat(move || hash_sekarang(&kata_sandi)).await
}

/// Tanpa hash, tetap menghitung terhadap hash palsu. Dengan begitu lamanya
/// jawaban tidak membocorkan apakah sebuah akun ada.
pub async fn cocok(kata_sandi: String, hash: Option<String>) -> Result<bool, Galat> {
    static PALSU: LazyLock<Option<String>> = LazyLock::new(|| hash_sekarang("tidak dipakai").ok());
    berat(move || {
        let ada = hash.is_some();
        let hash = hash.or_else(|| PALSU.clone()).context("hash palsu")?;
        let hash = PasswordHash::new(&hash).map_err(|e| anyhow!("hash rusak: {e}"))?;
        let cocok = Argon2::default()
            .verify_password(kata_sandi.as_bytes(), &hash)
            .is_ok();
        Ok(ada && cocok)
    })
    .await
}

/// Token 256 bit untuk dikirim ke pengguna, dan hash-nya untuk disimpan.
pub fn token() -> anyhow::Result<(String, Vec<u8>)> {
    let mut acak = [0u8; 32];
    getrandom::fill(&mut acak).map_err(|e| anyhow!("sumber acak gagal: {e}"))?;
    let token = URL_SAFE_NO_PAD.encode(acak);
    let hash = sidik(&token);
    Ok((token, hash))
}

pub fn sidik(teks: &str) -> Vec<u8> {
    Sha256::digest(teks.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn kata_sandi_hanya_cocok_dengan_hash_miliknya() {
        let h = hash("sepuluh-huruf".into()).await.expect("hash");
        assert!(h.starts_with("$argon2id$"));
        let cocok = async |sandi: &str, h: Option<String>| cocok(sandi.into(), h).await.ok();
        assert_eq!(cocok("sepuluh-huruf", Some(h.clone())).await, Some(true));
        assert_eq!(cocok("Sepuluh-huruf", Some(h)).await, Some(false));
        // Hash palsu tidak pernah meloloskan siapa pun.
        assert_eq!(cocok("tidak dipakai", None).await, Some(false));
    }

    #[test]
    fn token_selalu_berbeda_dan_bisa_dicari_lewat_sidiknya() {
        let (a, sidik_a) = token().expect("token");
        let (b, _) = token().expect("token");
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert_eq!(sidik(&a), sidik_a);
    }
}
