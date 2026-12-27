-- Asisten AI: persetujuan owner, dan catatan pemakaian untuk kuota dan biaya.
-- Isi pertanyaan dan jawabannya sengaja tidak disimpan.

CREATE TABLE pengaturan_ai (
    organisasi_id  uuid PRIMARY KEY REFERENCES organisasi,
    aktif          boolean NOT NULL,
    -- Nomor ketentuan yang disetujui. Ketentuan baru perlu persetujuan baru.
    ketentuan      smallint NOT NULL CHECK (ketentuan > 0),
    disetujui_oleh uuid NOT NULL REFERENCES pengguna,
    disetujui_pada timestamptz NOT NULL DEFAULT now()
);

CREATE TYPE hasil_ai AS ENUM ('berjalan', 'selesai', 'gagal');

CREATE TABLE pemakaian_ai (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    pengguna_id   uuid NOT NULL REFERENCES pengguna,
    peran         peran NOT NULL,
    model         text NOT NULL,
    hasil         hasil_ai NOT NULL DEFAULT 'berjalan',
    token_masuk   bigint NOT NULL DEFAULT 0 CHECK (token_masuk >= 0),
    -- Bagian dari token masuk yang dibaca dari cache.
    token_cache   bigint NOT NULL DEFAULT 0 CHECK (token_cache >= 0),
    token_keluar  bigint NOT NULL DEFAULT 0 CHECK (token_keluar >= 0),
    -- Sepersemiliar dolar, menurut harga pada hari itu.
    biaya         bigint NOT NULL DEFAULT 0 CHECK (biaya >= 0),
    dibuat_pada   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON pemakaian_ai (organisasi_id, dibuat_pada);
CREATE INDEX ON pemakaian_ai (pengguna_id);

ALTER TABLE pengaturan_ai ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON pengaturan_ai TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
GRANT SELECT, INSERT, UPDATE (aktif, ketentuan, disetujui_oleh, disetujui_pada) ON pengaturan_ai TO kos_aplikasi;

ALTER TABLE pemakaian_ai ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON pemakaian_ai TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
GRANT SELECT, INSERT, UPDATE (hasil, token_masuk, token_cache, token_keluar, biaya) ON pemakaian_ai TO kos_aplikasi;
