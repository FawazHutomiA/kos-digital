-- Lantai, tipe kamar, kamar, dan barang.
--
-- Properti dari Sprint 1 mendapat satu lantai tanpa kamar, lalu dilengkapi owner.

CREATE TYPE zona_waktu AS ENUM ('wib', 'wita', 'wit');

-- Setiap jenis punya bentuk sendiri di 3D, jadi daftarnya ikut kode.
CREATE TYPE jenis_barang AS ENUM ('ac', 'kipas', 'kasur', 'lemari', 'meja', 'kamar_mandi', 'lampu');

ALTER TABLE properti
    ADD COLUMN zona_waktu zona_waktu NOT NULL DEFAULT 'wib',
    ADD COLUMN jumlah_lantai smallint NOT NULL DEFAULT 1 CHECK (jumlah_lantai BETWEEN 1 AND 6);

-- Ukuran dalam sentimeter dan uang dalam rupiah, supaya tidak ada pembulatan.
CREATE TABLE tipe_kamar (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    properti_id   uuid NOT NULL,
    nama          text NOT NULL CHECK (length(nama) BETWEEN 1 AND 100),
    lebar_cm      integer NOT NULL CHECK (lebar_cm BETWEEN 240 AND 600),
    panjang_cm    integer NOT NULL CHECK (panjang_cm BETWEEN 240 AND 700),
    harga         bigint NOT NULL CHECK (harga BETWEEN 0 AND 1000000000),
    barang        jenis_barang[] NOT NULL,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, properti_id, id),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id)
);
CREATE UNIQUE INDEX tipe_kamar_nama_unik ON tipe_kamar (properti_id, lower(nama));

-- Kunci asing menyertakan properti, jadi tipe milik properti lain tidak bisa dipakai.
CREATE TABLE kamar (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id   uuid NOT NULL,
    properti_id     uuid NOT NULL,
    tipe_id         uuid NOT NULL,
    nomor           text NOT NULL CHECK (nomor ~ '^[A-Za-z0-9-]{1,10}$'),
    lantai          smallint NOT NULL CHECK (lantai BETWEEN 1 AND 6),
    -- Kosong berarti mengikuti harga tipenya.
    harga_khusus    bigint CHECK (harga_khusus BETWEEN 0 AND 1000000000),
    dibuat_pada     timestamptz NOT NULL DEFAULT now(),
    diarsipkan_pada timestamptz,
    UNIQUE (organisasi_id, id),
    FOREIGN KEY (organisasi_id, properti_id, tipe_id) REFERENCES tipe_kamar (organisasi_id, properti_id, id)
);
-- Nomor kamar yang diarsipkan boleh dipakai lagi.
CREATE UNIQUE INDEX kamar_nomor_unik ON kamar (properti_id, lower(nomor)) WHERE diarsipkan_pada IS NULL;
CREATE INDEX ON kamar (organisasi_id, properti_id, tipe_id);

-- Satu baris untuk setiap barang fisik. Barang yang dilepas tidak pernah dihapus.
CREATE TABLE barang (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    kamar_id      uuid NOT NULL,
    jenis         jenis_barang NOT NULL,
    -- Kosong berarti owner belum mengisinya.
    dipasang      date,
    dilepas       date,
    UNIQUE (organisasi_id, id),
    CHECK (dilepas >= dipasang),
    FOREIGN KEY (organisasi_id, kamar_id) REFERENCES kamar (organisasi_id, id)
);
CREATE UNIQUE INDEX barang_terpasang_unik ON barang (kamar_id, jenis) WHERE dilepas IS NULL;
CREATE INDEX ON barang (organisasi_id, kamar_id);

ALTER TABLE tipe_kamar ENABLE ROW LEVEL SECURITY;
ALTER TABLE kamar ENABLE ROW LEVEL SECURITY;
ALTER TABLE barang ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON tipe_kamar TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON kamar TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON barang TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Kamar dan barang tidak bisa dihapus lewat aplikasi.
GRANT UPDATE (nama, zona_waktu, jumlah_lantai) ON properti TO kos_aplikasi;
GRANT SELECT, INSERT, DELETE, UPDATE (nama, lebar_cm, panjang_cm, harga, barang) ON tipe_kamar TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (tipe_id, nomor, lantai, harga_khusus, diarsipkan_pada) ON kamar TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (dipasang, dilepas) ON barang TO kos_aplikasi;
