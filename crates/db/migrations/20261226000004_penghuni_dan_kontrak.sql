-- Penghuni, kontrak, dan proses keluar.

CREATE TYPE status_kontrak AS ENUM ('usulan', 'aktif', 'selesai', 'batal');
CREATE TYPE kondisi_barang AS ENUM ('baik', 'rusak', 'hilang');

-- Tanggal lahir dan nomor KTP sengaja tidak disimpan. Wali hanya diisi untuk
-- penghuni di bawah 18 tahun, dan wali itu yang memberi persetujuan.
CREATE TABLE penghuni (
    id                uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id     uuid NOT NULL REFERENCES organisasi,
    nama              text NOT NULL CHECK (length(nama) BETWEEN 1 AND 100),
    nomor_hp          text NOT NULL CHECK (nomor_hp ~ '^\+62[0-9]{8,12}$'),
    wali_nama         text CHECK (length(wali_nama) BETWEEN 1 AND 100),
    wali_nomor_hp     text CHECK (wali_nomor_hp ~ '^\+62[0-9]{8,12}$'),
    persetujuan_versi smallint NOT NULL,
    persetujuan_pada  timestamptz NOT NULL DEFAULT now(),
    -- Akun untuk masuk. Satu akun boleh dipakai beberapa penghuni, misalnya wali dua anak.
    keanggotaan_id    uuid,
    dibuat_pada       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, id),
    CHECK (num_nonnulls(wali_nama, wali_nomor_hp) IN (0, 2)),
    FOREIGN KEY (organisasi_id, keanggotaan_id) REFERENCES keanggotaan (organisasi_id, id)
);
CREATE INDEX ON penghuni (organisasi_id, keanggotaan_id);

CREATE TABLE kontrak (
    id             uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id  uuid NOT NULL,
    penghuni_id    uuid NOT NULL,
    -- Kamar yang ditempati sekarang. Kamar sebelumnya ada di ketentuan_kontrak.
    kamar_id       uuid NOT NULL,
    status         status_kontrak NOT NULL,
    mulai          date NOT NULL,
    -- Kosong berarti tanpa batas waktu.
    sampai         date,
    tanggal_tagih  smallint NOT NULL CHECK (tanggal_tagih BETWEEN 1 AND 31),
    jaminan        bigint NOT NULL CHECK (jaminan BETWEEN 0 AND 1000000000),
    rencana_keluar date,
    berakhir       date,
    alasan_batal   text CHECK (length(alasan_batal) BETWEEN 1 AND 200),
    dibuat_oleh    uuid NOT NULL REFERENCES pengguna,
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, id),
    CHECK (sampai >= mulai),
    CHECK (berakhir >= mulai),
    CHECK ((status = 'selesai') = (berakhir IS NOT NULL)),
    FOREIGN KEY (organisasi_id, penghuni_id) REFERENCES penghuni (organisasi_id, id),
    FOREIGN KEY (organisasi_id, kamar_id) REFERENCES kamar (organisasi_id, id)
);
-- Penjaga terakhir terhadap dua kontrak di kamar yang sama.
CREATE UNIQUE INDEX kontrak_aktif_unik ON kontrak (kamar_id) WHERE status = 'aktif';
CREATE INDEX ON kontrak (organisasi_id, kamar_id);
CREATE INDEX ON kontrak (organisasi_id, penghuni_id);

-- Harga yang disepakati disalin ke sini, jadi perubahan harga tipe tidak
-- menyentuh kontrak. Setiap baris berlaku sampai baris berikutnya.
CREATE TABLE ketentuan_kontrak (
    organisasi_id uuid NOT NULL,
    kontrak_id    uuid NOT NULL,
    berlaku       date NOT NULL,
    kamar_id      uuid NOT NULL,
    -- Rupiah per bulan, walaupun dibayar beberapa bulan sekaligus.
    harga         bigint NOT NULL CHECK (harga BETWEEN 0 AND 1000000000),
    periode_bulan smallint NOT NULL CHECK (periode_bulan IN (1, 3, 6, 12)),
    PRIMARY KEY (kontrak_id, berlaku),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id),
    FOREIGN KEY (organisasi_id, kamar_id) REFERENCES kamar (organisasi_id, id)
);

CREATE TABLE pemeriksaan_barang (
    organisasi_id uuid NOT NULL,
    kontrak_id    uuid NOT NULL,
    barang_id     uuid NOT NULL,
    kondisi       kondisi_barang NOT NULL,
    biaya         bigint NOT NULL CHECK (biaya BETWEEN 0 AND 1000000000),
    PRIMARY KEY (kontrak_id, barang_id),
    CHECK (kondisi <> 'baik' OR biaya = 0),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id),
    FOREIGN KEY (organisasi_id, barang_id) REFERENCES barang (organisasi_id, id)
);

-- Potongan jaminan selain barang, misalnya sewa yang belum dibayar.
CREATE TABLE potongan_jaminan (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    kontrak_id    uuid NOT NULL,
    keterangan    text NOT NULL CHECK (length(keterangan) BETWEEN 1 AND 100),
    jumlah        bigint NOT NULL CHECK (jumlah BETWEEN 1 AND 1000000000),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id)
);
CREATE INDEX ON potongan_jaminan (organisasi_id, kontrak_id);

-- Undangan untuk penghuni yang datanya sudah ada. Akunnya langsung tersambung.
ALTER TABLE undangan
    ADD COLUMN penghuni_id uuid,
    ADD FOREIGN KEY (organisasi_id, penghuni_id) REFERENCES penghuni (organisasi_id, id);

ALTER TABLE penghuni ENABLE ROW LEVEL SECURITY;
ALTER TABLE kontrak ENABLE ROW LEVEL SECURITY;
ALTER TABLE ketentuan_kontrak ENABLE ROW LEVEL SECURITY;
ALTER TABLE pemeriksaan_barang ENABLE ROW LEVEL SECURITY;
ALTER TABLE potongan_jaminan ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON penghuni TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON kontrak TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON ketentuan_kontrak TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON pemeriksaan_barang TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON potongan_jaminan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Kontrak, pemeriksaan, dan potongan tidak bisa dihapus lewat aplikasi.
GRANT SELECT, INSERT, UPDATE (nama, nomor_hp, wali_nama, wali_nomor_hp) ON penghuni TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (kamar_id, status, sampai, jaminan, rencana_keluar, berakhir, alasan_batal)
    ON kontrak TO kos_aplikasi;
GRANT SELECT, INSERT, DELETE ON ketentuan_kontrak TO kos_aplikasi;
GRANT SELECT, INSERT ON pemeriksaan_barang TO kos_aplikasi;
GRANT SELECT, INSERT ON potongan_jaminan TO kos_aplikasi;
GRANT SELECT (penghuni_id) ON undangan TO kos_aplikasi;
