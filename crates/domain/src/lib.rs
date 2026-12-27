//! Aturan bisnis murni. Crate ini tidak mengenal database maupun HTTP,
//! sehingga setiap aturan bisa diuji tanpa menyiapkan apa pun.

pub mod akun;
pub mod impor;
pub mod kontrak;
pub mod kos;
pub mod langganan;
pub mod laporan;
pub mod layanan;
pub mod notifikasi;
pub mod perawatan;
pub mod tagihan;
