-- Hitungan pemakaian fitur selama pilot. Hanya jumlah, tanpa nama atau akun.

CREATE TYPE fitur AS ENUM ('bangunan_3d', 'daftar_kamar', 'catat_pembayaran');

CREATE TABLE pemakaian (
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    tanggal       date NOT NULL,
    fitur         fitur NOT NULL,
    peran         peran NOT NULL,
    jumlah        integer NOT NULL CHECK (jumlah > 0),
    -- Jumlah detik semua pemakaian itu, untuk fitur yang diukur lamanya.
    detik         bigint NOT NULL DEFAULT 0 CHECK (detik >= 0),
    PRIMARY KEY (organisasi_id, tanggal, fitur, peran)
);

ALTER TABLE pemakaian ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON pemakaian TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
GRANT SELECT, INSERT, UPDATE (jumlah, detik) ON pemakaian TO kos_aplikasi;
