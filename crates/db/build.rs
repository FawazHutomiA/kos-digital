// Migrasi ditanam saat kompilasi, jadi berkas baru harus memicu kompilasi ulang.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
