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
# ca-certificates untuk penyimpanan berkas, dan pg_dump untuk cadangan harian.
# pg_dump harus seversi dengan databasenya, dan Debian baru punya versi 17.
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates postgresql-common \
    && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
    && apt-get install --yes --no-install-recommends postgresql-client-18 \
    && rm -rf /var/lib/apt/lists/*
ENV PATH=/usr/lib/postgresql/18/bin:$PATH
COPY --from=buat /app/target/release/kos-api /usr/local/bin/kos-api
# Vercel mengirim permintaan ke port 80.
ENV ALAMAT_API=0.0.0.0:80
CMD ["kos-api"]
