-- Detak terakhir setiap layanan latar, dipakai halaman status.
CREATE TABLE detak_layanan (
    nama     text PRIMARY KEY CHECK (nama <> ''),
    terakhir timestamptz NOT NULL
);
