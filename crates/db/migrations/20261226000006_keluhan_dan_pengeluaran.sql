-- Keluhan, servis barang, dan pengeluaran.

CREATE TYPE status_keluhan AS ENUM ('baru', 'dikerjakan', 'menunggu_konfirmasi', 'selesai');
CREATE TYPE kategori_pengeluaran AS ENUM
    ('servis', 'listrik', 'air', 'internet', 'kebersihan', 'gaji', 'pajak', 'barang', 'lain');

-- Berkas sekarang milik satu kontrak (bukti transfer) atau satu properti (foto dan nota).
ALTER TABLE berkas
    ALTER COLUMN kontrak_id DROP NOT NULL,
    ADD COLUMN properti_id uuid,
    ADD FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id),
    ADD CHECK (num_nonnulls(kontrak_id, properti_id) = 1);

ALTER TABLE kamar ADD UNIQUE (organisasi_id, properti_id, id);
ALTER TABLE barang ADD UNIQUE (organisasi_id, kamar_id, id);

CREATE TABLE keluhan (
    id             uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id  uuid NOT NULL,
    properti_id    uuid NOT NULL,
    -- Kosong berarti area bersama.
    kamar_id       uuid,
    barang_id      uuid,
    pelapor_id     uuid NOT NULL REFERENCES pengguna,
    -- Kunci dari pengirim, supaya laporan yang terkirim dua kali tercatat sekali.
    kunci          uuid NOT NULL,
    isi            text NOT NULL CHECK (length(isi) BETWEEN 1 AND 1000),
    status         status_keluhan NOT NULL DEFAULT 'baru',
    -- Kapan status terakhir berubah.
    berubah_pada   timestamptz NOT NULL DEFAULT now(),
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, id),
    UNIQUE (organisasi_id, properti_id, id),
    UNIQUE (organisasi_id, kunci),
    CHECK (barang_id IS NULL OR kamar_id IS NOT NULL),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id),
    FOREIGN KEY (organisasi_id, properti_id, kamar_id) REFERENCES kamar (organisasi_id, properti_id, id),
    FOREIGN KEY (organisasi_id, kamar_id, barang_id) REFERENCES barang (organisasi_id, kamar_id, id)
);
CREATE INDEX ON keluhan (organisasi_id, properti_id) WHERE status <> 'selesai';
CREATE INDEX ON keluhan (organisasi_id, pelapor_id);

CREATE TABLE keluhan_foto (
    organisasi_id uuid NOT NULL,
    keluhan_id    uuid NOT NULL,
    berkas_id     uuid PRIMARY KEY,
    FOREIGN KEY (organisasi_id, keluhan_id) REFERENCES keluhan (organisasi_id, id),
    FOREIGN KEY (organisasi_id, berkas_id) REFERENCES berkas (organisasi_id, id)
);
CREATE INDEX ON keluhan_foto (organisasi_id, keluhan_id);

-- Setiap perubahan status. Tidak bisa diubah atau dihapus.
CREATE TABLE keluhan_log (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    keluhan_id    uuid NOT NULL,
    pelaku_id     uuid NOT NULL REFERENCES pengguna,
    status        status_keluhan NOT NULL,
    catatan       text CHECK (length(catatan) BETWEEN 1 AND 500),
    waktu         timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (organisasi_id, keluhan_id) REFERENCES keluhan (organisasi_id, id)
);
CREATE INDEX ON keluhan_log (organisasi_id, keluhan_id);

-- Servis adalah pengeluaran yang menyebut barangnya. Karena barisnya hanya satu,
-- biayanya tidak mungkin terhitung dua kali.
CREATE TABLE pengeluaran (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id   uuid NOT NULL,
    properti_id     uuid NOT NULL,
    kategori        kategori_pengeluaran NOT NULL,
    kamar_id        uuid,
    barang_id       uuid,
    keluhan_id      uuid,
    kunci           uuid NOT NULL,
    tanggal         date NOT NULL,
    -- Servis bergaransi boleh nol.
    jumlah          bigint NOT NULL CHECK (jumlah BETWEEN 0 AND 100000000000),
    catatan         text NOT NULL CHECK (length(catatan) BETWEEN 1 AND 200),
    berkas_id       uuid UNIQUE,
    dicatat_oleh    uuid NOT NULL REFERENCES pengguna,
    dicatat_pada    timestamptz NOT NULL DEFAULT now(),
    dibatalkan_oleh uuid REFERENCES pengguna,
    dibatalkan_pada timestamptz,
    alasan_batal    text CHECK (length(alasan_batal) BETWEEN 1 AND 200),
    UNIQUE (organisasi_id, kunci),
    CHECK ((kategori = 'servis') = (barang_id IS NOT NULL)),
    CHECK ((barang_id IS NULL) = (kamar_id IS NULL)),
    CHECK (keluhan_id IS NULL OR barang_id IS NOT NULL),
    CHECK (jumlah > 0 OR kategori = 'servis'),
    CHECK (num_nonnulls(dibatalkan_oleh, dibatalkan_pada, alasan_batal) IN (0, 3)),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id),
    FOREIGN KEY (organisasi_id, properti_id, kamar_id) REFERENCES kamar (organisasi_id, properti_id, id),
    FOREIGN KEY (organisasi_id, kamar_id, barang_id) REFERENCES barang (organisasi_id, kamar_id, id),
    FOREIGN KEY (organisasi_id, properti_id, keluhan_id) REFERENCES keluhan (organisasi_id, properti_id, id),
    FOREIGN KEY (organisasi_id, berkas_id) REFERENCES berkas (organisasi_id, id)
);
CREATE INDEX ON pengeluaran (organisasi_id, properti_id, tanggal);
CREATE INDEX ON pengeluaran (organisasi_id, barang_id) WHERE barang_id IS NOT NULL;

-- Harga barang baru, untuk saran ganti. Tanpa harga, sarannya tidak dihitung.
CREATE TABLE harga_barang (
    organisasi_id uuid NOT NULL,
    properti_id   uuid NOT NULL,
    jenis         jenis_barang NOT NULL,
    harga         bigint NOT NULL CHECK (harga BETWEEN 1 AND 1000000000),
    PRIMARY KEY (properti_id, jenis),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id)
);

ALTER TABLE keluhan ENABLE ROW LEVEL SECURITY;
ALTER TABLE keluhan_foto ENABLE ROW LEVEL SECURITY;
ALTER TABLE keluhan_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE pengeluaran ENABLE ROW LEVEL SECURITY;
ALTER TABLE harga_barang ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON keluhan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON keluhan_foto TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON keluhan_log TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON pengeluaran TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON harga_barang TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Laporan dan pengeluaran tidak bisa dihapus. Pengeluaran dikoreksi lewat pembatalan.
GRANT SELECT, INSERT, UPDATE (status, berubah_pada) ON keluhan TO kos_aplikasi;
GRANT SELECT, INSERT ON keluhan_foto TO kos_aplikasi;
GRANT SELECT, INSERT ON keluhan_log TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (dibatalkan_oleh, dibatalkan_pada, alasan_batal) ON pengeluaran TO kos_aplikasi;
GRANT SELECT, INSERT, DELETE ON harga_barang TO kos_aplikasi;
