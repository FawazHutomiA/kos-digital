-- Akun, organisasi, dan hak akses.
--
-- Data milik pelanggan hanya dibaca lewat peran kos_aplikasi, yang tunduk pada
-- Row-Level Security. Pemilik tabel dipakai untuk hal yang terjadi sebelum
-- organisasinya diketahui: masuk, mendaftar, dan menerima undangan.

CREATE TYPE peran AS ENUM ('owner', 'penjaga', 'penghuni');

CREATE TABLE pengguna (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    nama        text NOT NULL CHECK (length(nama) BETWEEN 1 AND 100),
    email       text UNIQUE CHECK (email = lower(email)),
    nomor_hp    text UNIQUE CHECK (nomor_hp ~ '^\+62[0-9]{8,12}$'),
    kata_sandi  text NOT NULL,
    dibuat_pada timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(email, nomor_hp) >= 1)
);

-- Token asli hanya ada di cookie pengguna. Yang disimpan adalah SHA-256-nya.
CREATE TABLE sesi (
    id               uuid PRIMARY KEY DEFAULT uuidv7(),
    token_hash       bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    pengguna_id      uuid NOT NULL REFERENCES pengguna ON DELETE CASCADE,
    perangkat        text NOT NULL,
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    terakhir_dipakai timestamptz NOT NULL DEFAULT now(),
    kedaluwarsa      timestamptz NOT NULL
);
CREATE INDEX ON sesi (pengguna_id);

-- Pembatas percobaan. Kunci berupa hash dari email atau alamat IP, dan dihapus
-- setelah sehari.
CREATE TABLE percobaan (
    id    bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kunci bytea NOT NULL,
    waktu timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON percobaan (kunci, waktu);

CREATE TABLE organisasi (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    nama        text NOT NULL CHECK (length(nama) BETWEEN 1 AND 100),
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE keanggotaan (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    pengguna_id   uuid NOT NULL REFERENCES pengguna,
    peran         peran NOT NULL,
    lihat_nominal boolean NOT NULL DEFAULT false CHECK (NOT lihat_nominal OR peran = 'penjaga'),
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    dicabut_pada  timestamptz,
    UNIQUE (organisasi_id, pengguna_id),
    UNIQUE (organisasi_id, id)
);
CREATE INDEX ON keanggotaan (pengguna_id);

-- Lantai, tipe, dan kamar menyusul di Sprint 2.
CREATE TABLE properti (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    nama          text NOT NULL CHECK (length(nama) BETWEEN 1 AND 100),
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, id)
);
CREATE UNIQUE INDEX properti_nama_unik ON properti (organisasi_id, lower(nama));

-- Kunci asing menyertakan organisasi, jadi anggota organisasi A tidak bisa
-- ditugaskan ke properti organisasi B.
CREATE TABLE penugasan (
    organisasi_id  uuid NOT NULL,
    keanggotaan_id uuid NOT NULL,
    properti_id    uuid NOT NULL,
    PRIMARY KEY (keanggotaan_id, properti_id),
    FOREIGN KEY (organisasi_id, keanggotaan_id) REFERENCES keanggotaan (organisasi_id, id),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id)
);
CREATE INDEX ON penugasan (organisasi_id, properti_id);

CREATE TABLE undangan (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id   uuid NOT NULL REFERENCES organisasi,
    token_hash      bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    peran           peran NOT NULL,
    dibuat_oleh     uuid NOT NULL REFERENCES pengguna,
    dibuat_pada     timestamptz NOT NULL DEFAULT now(),
    kedaluwarsa     timestamptz NOT NULL,
    dipakai_pada    timestamptz,
    dipakai_oleh    uuid REFERENCES pengguna,
    dibatalkan_pada timestamptz,
    UNIQUE (organisasi_id, id)
);

CREATE TABLE undangan_properti (
    organisasi_id uuid NOT NULL,
    undangan_id   uuid NOT NULL,
    properti_id   uuid NOT NULL,
    PRIMARY KEY (undangan_id, properti_id),
    FOREIGN KEY (organisasi_id, undangan_id) REFERENCES undangan (organisasi_id, id),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id)
);

-- Tautan sekali pakai untuk membuat kata sandi baru.
-- organisasi_id kosong berarti dibuat admin platform, bukan owner.
CREATE TABLE tautan_sandi (
    token_hash    bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    pengguna_id   uuid NOT NULL REFERENCES pengguna ON DELETE CASCADE,
    organisasi_id uuid REFERENCES organisasi,
    kedaluwarsa   timestamptz NOT NULL
);
CREATE INDEX ON tautan_sandi (pengguna_id);

CREATE TABLE log_audit (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    pelaku_id     uuid NOT NULL REFERENCES pengguna,
    aksi          text NOT NULL CHECK (aksi <> ''),
    sasaran       text NOT NULL DEFAULT '',
    waktu         timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON log_audit (organisasi_id, id DESC);

-- Peran berlaku untuk seluruh server, jadi uji yang berjalan bersamaan bisa
-- membuatnya pada saat yang sama.
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'kos_aplikasi') THEN
        CREATE ROLE kos_aplikasi NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END $$;

DO $$
BEGIN
    IF NOT pg_has_role(current_user, 'kos_aplikasi', 'SET') THEN
        EXECUTE format('GRANT kos_aplikasi TO %I WITH INHERIT FALSE, SET TRUE', current_user);
    END IF;
END $$;

-- Kosong bila belum diisi, dan perbandingan dengan kosong tidak pernah cocok.
CREATE FUNCTION organisasi_aktif() RETURNS uuid
    LANGUAGE sql STABLE
    RETURN nullif(current_setting('kos.organisasi', true), '')::uuid;

-- Owner hanya boleh membuatkan kata sandi baru untuk akun yang tidak dipakai di
-- organisasi lain. Tanpa ini owner A bisa mengambil alih akun di organisasi B.
CREATE FUNCTION hanya_di_organisasi(pengguna uuid, organisasi uuid) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    RETURN coalesce((
        SELECT bool_and(k.organisasi_id = organisasi AND k.peran <> 'owner')
        FROM public.keanggotaan k
        WHERE k.pengguna_id = pengguna AND k.dicabut_pada IS NULL
    ), false);

ALTER TABLE pengguna ENABLE ROW LEVEL SECURITY;
ALTER TABLE sesi ENABLE ROW LEVEL SECURITY;
ALTER TABLE percobaan ENABLE ROW LEVEL SECURITY;
ALTER TABLE organisasi ENABLE ROW LEVEL SECURITY;
ALTER TABLE keanggotaan ENABLE ROW LEVEL SECURITY;
ALTER TABLE properti ENABLE ROW LEVEL SECURITY;
ALTER TABLE penugasan ENABLE ROW LEVEL SECURITY;
ALTER TABLE undangan ENABLE ROW LEVEL SECURITY;
ALTER TABLE undangan_properti ENABLE ROW LEVEL SECURITY;
ALTER TABLE tautan_sandi ENABLE ROW LEVEL SECURITY;
ALTER TABLE log_audit ENABLE ROW LEVEL SECURITY;

CREATE POLICY milik_organisasi ON organisasi TO kos_aplikasi USING (id = organisasi_aktif());
CREATE POLICY milik_organisasi ON keanggotaan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON properti TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON penugasan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON undangan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON undangan_properti TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON tautan_sandi TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON log_audit TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
-- Keanggotaan di dalam subquery ikut disaring kebijakannya sendiri.
CREATE POLICY anggota_organisasi ON pengguna TO kos_aplikasi
    USING (EXISTS (SELECT FROM keanggotaan k WHERE k.pengguna_id = pengguna.id));
CREATE POLICY anggota_organisasi ON sesi TO kos_aplikasi
    USING (EXISTS (SELECT FROM keanggotaan k WHERE k.pengguna_id = sesi.pengguna_id));

-- Hanya yang benar-benar dipakai. Kata sandi dan token tidak pernah terbaca,
-- dan log audit tidak bisa diubah atau dihapus.
GRANT SELECT (id, nama, email, nomor_hp) ON pengguna TO kos_aplikasi;
GRANT SELECT (pengguna_id), DELETE ON sesi TO kos_aplikasi;
GRANT SELECT ON organisasi TO kos_aplikasi;
GRANT SELECT, UPDATE (lihat_nominal, dicabut_pada) ON keanggotaan TO kos_aplikasi;
GRANT SELECT, INSERT ON properti TO kos_aplikasi;
GRANT SELECT, INSERT, DELETE ON penugasan TO kos_aplikasi;
GRANT SELECT (id, organisasi_id, peran, dibuat_oleh, dibuat_pada, kedaluwarsa, dipakai_pada, dibatalkan_pada),
      INSERT, UPDATE (dibatalkan_pada) ON undangan TO kos_aplikasi;
GRANT SELECT, INSERT ON undangan_properti TO kos_aplikasi;
GRANT SELECT (pengguna_id, organisasi_id), INSERT, DELETE ON tautan_sandi TO kos_aplikasi;
GRANT SELECT, INSERT ON log_audit TO kos_aplikasi;
