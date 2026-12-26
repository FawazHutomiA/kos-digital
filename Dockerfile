# API Rust untuk Vercel. Halaman web dibuat terpisah, lihat vercel.json.
# Image Rust resmi sering terlambat dari rilisnya, jadi versi yang tepat
# dipasang rustup sesuai rust-toolchain.toml.
FROM rust:1.100.1-slim-trixie AS buat
WORKDIR /app
COPY rust-toolchain.toml Cargo.toml ./
RUN rustup toolchain install
COPY .cargo .cargo
COPY crates crates
RUN cargo build --release -p kos-api && strip target/release/kos-api

FROM debian:trixie-slim
COPY --from=buat /app/target/release/kos-api /usr/local/bin/kos-api
# Vercel mengirim permintaan ke port 80.
ENV ALAMAT_API=0.0.0.0:80
CMD ["kos-api"]
