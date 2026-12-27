//! Sandi Web Push: isi pesan menurut RFC 8291 dan pengenal server menurut RFC 8292.
//!
//! Layanan push milik Google, Apple, dan Mozilla hanya mengantar. Isinya cuma
//! bisa dibuka oleh browser yang mendaftar.

use anyhow::anyhow;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    agreement::{self, ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey},
    hkdf::{HKDF_SHA256, KeyType, Salt},
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};

/// Ukuran satu rekaman. Pesan kita selalu muat di satu rekaman.
const REKAMAN: u32 = 4096;
/// Sisa setelah kepala, penutup, dan tanda keaslian.
pub const BATAS_ISI: usize = 3000;

struct Panjang(usize);

impl KeyType for Panjang {
    fn len(&self) -> usize {
        self.0
    }
}

fn gagal(sebab: &'static str) -> impl Fn(ring::error::Unspecified) -> anyhow::Error {
    move |_| anyhow!(sebab)
}

/// HKDF-SHA256 untuk hasil paling banyak satu blok.
fn turunkan<const N: usize>(garam: &[u8], bahan: &[u8], info: &[u8]) -> anyhow::Result<[u8; N]> {
    let mut hasil = [0; N];
    Salt::new(HKDF_SHA256, garam)
        .extract(bahan)
        .expand(&[info], Panjang(N))
        .and_then(|o| o.fill(&mut hasil))
        .map_err(gagal("kunci pesan tidak bisa diturunkan"))?;
    Ok(hasil)
}

/// Kunci pesan dan nonce-nya, dari rahasia bersama kedua pihak.
fn kunci_pesan(
    bersama: &[u8],
    auth: &[u8],
    penerima: &[u8],
    pengirim: &[u8],
    garam: &[u8],
) -> anyhow::Result<([u8; 16], [u8; 12])> {
    let info = [b"WebPush: info\0", penerima, pengirim].concat();
    let bahan: [u8; 32] = turunkan(auth, bersama, &info)?;
    Ok((
        turunkan(garam, &bahan, b"Content-Encoding: aes128gcm\0")?,
        turunkan(garam, &bahan, b"Content-Encoding: nonce\0")?,
    ))
}

fn bungkus(
    isi: &[u8],
    bersama: &[u8],
    auth: &[u8],
    penerima: &[u8],
    pengirim: &[u8],
    garam: &[u8; 16],
) -> anyhow::Result<Vec<u8>> {
    let (kunci, nonce) = kunci_pesan(bersama, auth, penerima, pengirim, garam)?;
    let kunci = UnboundKey::new(&AES_128_GCM, &kunci).map_err(gagal("kunci pesan tidak sah"))?;
    // 0x02 menandai rekaman terakhir.
    let mut rahasia = [isi, &[2]].concat();
    LessSafeKey::new(kunci)
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut rahasia,
        )
        .map_err(gagal("pesan tidak bisa disandikan"))?;
    let panjang = u8::try_from(pengirim.len())?;
    Ok([
        garam.as_slice(),
        &REKAMAN.to_be_bytes(),
        &[panjang],
        pengirim,
        &rahasia,
    ]
    .concat())
}

/// Sandikan satu pesan untuk satu browser.
pub fn sandikan(isi: &[u8], p256dh: &[u8], auth: &[u8]) -> anyhow::Result<Vec<u8>> {
    if isi.len() > BATAS_ISI {
        return Err(anyhow!("pesan push terlalu panjang"));
    }
    let acak = SystemRandom::new();
    let mut garam = [0; 16];
    acak.fill(&mut garam)
        .map_err(gagal("angka acak tidak tersedia"))?;
    let rahasia = EphemeralPrivateKey::generate(&ECDH_P256, &acak)
        .map_err(gagal("kunci sementara tidak bisa dibuat"))?;
    let publik = rahasia
        .compute_public_key()
        .map_err(gagal("kunci sementara tidak bisa dibuat"))?;
    let penerima = UnparsedPublicKey::new(&ECDH_P256, p256dh);
    agreement::agree_ephemeral(rahasia, &penerima, |bersama| {
        bungkus(isi, bersama, auth, p256dh, publik.as_ref(), &garam)
    })
    .map_err(gagal("kunci browser tidak sah"))?
}

/// Benar bila ini titik yang sah di kurva P-256.
pub fn kunci_browser_sah(p256dh: &[u8]) -> bool {
    sandikan(b"", p256dh, &[0; 16]).is_ok()
}

/// Kunci pengenal server. Dibuat sekali, lalu disimpan di database.
pub struct KunciServer {
    pasangan: EcdsaKeyPair,
}

impl KunciServer {
    /// Kunci baru dalam bentuk PKCS #8 dan bagian publiknya.
    pub fn buat() -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
        let acak = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &acak)
            .map_err(gagal("kunci server tidak bisa dibuat"))?;
        let publik = Self::baca(pkcs8.as_ref())?.publik().to_vec();
        Ok((pkcs8.as_ref().to_vec(), publik))
    }

    pub fn baca(pkcs8: &[u8]) -> anyhow::Result<Self> {
        let pasangan = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            pkcs8,
            &SystemRandom::new(),
        )
        .map_err(|e| anyhow!("kunci server rusak: {e}"))?;
        Ok(Self { pasangan })
    }

    fn publik(&self) -> &[u8] {
        self.pasangan.public_key().as_ref()
    }

    /// Isi kepala `Authorization` untuk satu layanan push.
    pub fn izin(&self, asal: &str, kontak: &str, sampai: i64) -> anyhow::Result<String> {
        let b64 = |isi: &[u8]| URL_SAFE_NO_PAD.encode(isi);
        let kepala = b64(br#"{"typ":"JWT","alg":"ES256"}"#);
        let isi = serde_json::json!({ "aud": asal, "exp": sampai, "sub": kontak }).to_string();
        let teks = format!("{kepala}.{}", b64(isi.as_bytes()));
        let tanda = self
            .pasangan
            .sign(&SystemRandom::new(), teks.as_bytes())
            .map_err(gagal("pengenal server tidak bisa ditandatangani"))?;
        Ok(format!(
            "vapid t={teks}.{}, k={}",
            b64(tanda.as_ref()),
            b64(self.publik())
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::ECDSA_P256_SHA256_FIXED;

    fn b(teks: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(teks).expect("base64")
    }

    /// Contoh resmi di RFC 8291 lampiran A.
    #[test]
    fn sandi_sama_dengan_contoh_rfc_8291() {
        let hasil = bungkus(
            b"When I grow up, I want to be a watermelon",
            &b("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"),
            &b("BTBZMqHH6r4Tts7J_aSIgg"),
            &b("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            &b("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"),
            &b("DGv6ra1nlYgDCS1FRnbzlw").try_into().expect("16 byte"),
        )
        .expect("tersandi");
        assert_eq!(
            URL_SAFE_NO_PAD.encode(hasil),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn browser_bisa_membuka_pesannya() {
        let acak = SystemRandom::new();
        let rahasia = EphemeralPrivateKey::generate(&ECDH_P256, &acak).expect("kunci");
        let publik = rahasia.compute_public_key().expect("publik");
        let auth = [7; 16];
        let pesan = sandikan(
            "Tagihan jatuh tempo besok".as_bytes(),
            publik.as_ref(),
            &auth,
        )
        .expect("tersandi");
        let (garam, sisa) = pesan.split_at(16);
        let (pengirim, isi) = sisa[5..].split_at(65);
        let mut isi = isi.to_vec();
        let lawan = UnparsedPublicKey::new(&ECDH_P256, pengirim);
        let terang = agreement::agree_ephemeral(rahasia, &lawan, |bersama| {
            let (kunci, nonce) =
                kunci_pesan(bersama, &auth, publik.as_ref(), pengirim, garam).expect("kunci");
            let kunci = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &kunci).expect("kunci"));
            kunci
                .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut isi)
                .expect("terbuka")
                .to_vec()
        })
        .expect("sepakat");
        assert_eq!(terang, b"Tagihan jatuh tempo besok\x02");
    }

    #[test]
    fn kunci_browser_yang_salah_ditolak() {
        let (_, publik) = KunciServer::buat().expect("kunci");
        assert!(kunci_browser_sah(&publik));
        assert!(!kunci_browser_sah(&[4; 65]));
        assert!(!kunci_browser_sah(b""));
    }

    #[test]
    fn pengenal_server_bisa_diperiksa_dengan_kunci_publiknya() {
        let (pkcs8, publik) = KunciServer::buat().expect("kunci");
        let izin = KunciServer::baca(&pkcs8)
            .expect("terbaca")
            .izin("https://push.example", "https://kos.example", 1_800_000_000)
            .expect("izin");
        let (t, k) = izin
            .strip_prefix("vapid t=")
            .and_then(|s| s.split_once(", k="))
            .expect("bentuk vapid");
        assert_eq!(b(k), publik);
        let (teks, tanda) = t.rsplit_once('.').expect("tiga bagian");
        ring::signature::UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, publik)
            .verify(teks.as_bytes(), &b(tanda))
            .expect("tanda tangan sah");
        let isi: serde_json::Value =
            serde_json::from_slice(&b(teks.split_once('.').expect("isi").1)).expect("json");
        assert_eq!(isi["aud"], "https://push.example");
        assert_eq!(isi["exp"], 1_800_000_000);
    }
}
