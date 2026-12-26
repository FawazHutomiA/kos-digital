-- Tagihan, pembayaran, bukti transfer, dan aturan denda.

CREATE TYPE jenis_tagihan AS ENUM ('sewa', 'keluar');
CREATE TYPE metode_bayar AS ENUM ('tunai', 'transfer', 'jaminan');
CREATE TYPE status_pembayaran AS ENUM ('menunggu', 'sah', 'ditolak', 'batal');

-- Aturan untuk tagihan yang akan terbit. Tagihan lama memakai salinannya sendiri.
ALTER TABLE properti
    ADD COLUMN tenggang_hari  smallint NOT NULL DEFAULT 3 CHECK (tenggang_hari BETWEEN 0 AND 60),
    ADD COLUMN denda_per_hari bigint NOT NULL DEFAULT 10000 CHECK (denda_per_hari BETWEEN 0 AND 1000000000),
    ADD COLUMN denda_maks     bigint NOT NULL DEFAULT 150000 CHECK (denda_maks BETWEEN 0 AND 1000000000),
    -- Rekening tujuan transfer dan petunjuk lain untuk penghuni.
    ADD COLUMN cara_bayar     text NOT NULL DEFAULT '' CHECK (length(cara_bayar) <= 500);

-- Awal periode pertama yang ditagih. Kosong untuk kontrak yang sudah ada sebelum
-- fitur ini, dan diisi saat tagihan pertamanya terbit.
ALTER TABLE kontrak ADD COLUMN tagih_sejak date CHECK (tagih_sejak >= mulai);

CREATE TABLE tagihan (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id   uuid NOT NULL,
    kontrak_id      uuid NOT NULL,
    jenis           jenis_tagihan NOT NULL,
    -- Awal periode, sekaligus jatuh temponya.
    dari            date NOT NULL,
    -- Awal periode berikutnya. Hanya untuk sewa.
    sampai          date,
    jumlah          bigint NOT NULL CHECK (jumlah BETWEEN 0 AND 100000000000),
    tenggang_hari   smallint NOT NULL CHECK (tenggang_hari >= 0),
    denda_per_hari  bigint NOT NULL CHECK (denda_per_hari >= 0),
    denda_maks      bigint NOT NULL CHECK (denda_maks >= 0),
    denda_dihapus   boolean NOT NULL DEFAULT false,
    dibatalkan_pada timestamptz,
    alasan_batal    text CHECK (length(alasan_batal) BETWEEN 1 AND 200),
    dibuat_pada     timestamptz NOT NULL DEFAULT now(),
    CHECK ((jenis = 'sewa') = (sampai IS NOT NULL)),
    CHECK (sampai > dari),
    CHECK (num_nonnulls(dibatalkan_pada, alasan_batal) IN (0, 2)),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id)
);
-- Penjaga terakhir terhadap tagihan ganda.
CREATE UNIQUE INDEX tagihan_sewa_unik ON tagihan (kontrak_id, dari) WHERE jenis = 'sewa';
CREATE UNIQUE INDEX tagihan_keluar_unik ON tagihan (kontrak_id) WHERE jenis = 'keluar';
CREATE INDEX ON tagihan (organisasi_id, kontrak_id, dari);

-- Isi berkasnya di Vercel Blob, dan hanya bisa dibuka lewat API.
CREATE TABLE berkas (
    id             uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id  uuid NOT NULL,
    kontrak_id     uuid NOT NULL,
    jenis          text NOT NULL CHECK (jenis IN ('image/jpeg', 'image/png', 'image/webp', 'application/pdf')),
    ukuran         integer NOT NULL CHECK (ukuran > 0),
    pengunggah_id  uuid NOT NULL REFERENCES pengguna,
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organisasi_id, id),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id)
);
CREATE INDEX ON berkas (organisasi_id, kontrak_id);

CREATE TABLE pembayaran (
    id             uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id  uuid NOT NULL,
    kontrak_id     uuid NOT NULL,
    -- Kunci dari pengirim. Permintaan yang terkirim dua kali memakai kunci yang sama.
    kunci          uuid NOT NULL,
    jumlah         bigint NOT NULL CHECK (jumlah BETWEEN 1 AND 100000000000),
    -- Tanggal uangnya diterima. Denda dihitung sampai tanggal ini.
    tanggal        date NOT NULL,
    metode         metode_bayar NOT NULL,
    status         status_pembayaran NOT NULL,
    berkas_id      uuid,
    dicatat_oleh   uuid NOT NULL REFERENCES pengguna,
    dicatat_pada   timestamptz NOT NULL DEFAULT now(),
    diputus_oleh   uuid REFERENCES pengguna,
    diputus_pada   timestamptz,
    alasan         text CHECK (length(alasan) BETWEEN 1 AND 200),
    nomor_kuitansi bigint,
    UNIQUE (organisasi_id, kunci),
    UNIQUE (organisasi_id, nomor_kuitansi),
    UNIQUE (berkas_id),
    CHECK (status <> 'sah' OR nomor_kuitansi IS NOT NULL),
    CHECK (status NOT IN ('menunggu', 'ditolak') OR nomor_kuitansi IS NULL),
    CHECK ((status = 'menunggu') = (diputus_pada IS NULL)),
    CHECK (num_nonnulls(diputus_oleh, diputus_pada) IN (0, 2)),
    CHECK ((status IN ('ditolak', 'batal')) = (alasan IS NOT NULL)),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id),
    FOREIGN KEY (organisasi_id, berkas_id) REFERENCES berkas (organisasi_id, id)
);
CREATE INDEX ON pembayaran (organisasi_id, kontrak_id);
CREATE INDEX ON pembayaran (organisasi_id) WHERE status = 'menunggu';

-- Nomor kuitansi berurutan per usaha kos, tanpa ada yang terlewat.
CREATE TABLE urutan_kuitansi (
    organisasi_id uuid PRIMARY KEY REFERENCES organisasi,
    terakhir      bigint NOT NULL
);

ALTER TABLE tagihan ENABLE ROW LEVEL SECURITY;
ALTER TABLE berkas ENABLE ROW LEVEL SECURITY;
ALTER TABLE pembayaran ENABLE ROW LEVEL SECURITY;
ALTER TABLE urutan_kuitansi ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON tagihan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON berkas TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON pembayaran TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON urutan_kuitansi TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Jumlah, tanggal, dan metode pembayaran tidak bisa diubah, dan pembayaran tidak
-- bisa dihapus. Tagihan hanya dihapus saat disusun ulang, selama belum dibayar.
GRANT SELECT, INSERT, DELETE, UPDATE (denda_dihapus, dibatalkan_pada, alasan_batal) ON tagihan TO kos_aplikasi;
GRANT SELECT, INSERT ON berkas TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (status, diputus_oleh, diputus_pada, alasan, nomor_kuitansi)
    ON pembayaran TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (terakhir) ON urutan_kuitansi TO kos_aplikasi;
GRANT UPDATE (tenggang_hari, denda_per_hari, denda_maks, cara_bayar) ON properti TO kos_aplikasi;
GRANT UPDATE (tagih_sejak) ON kontrak TO kos_aplikasi;

-- Kekurangan dari proses keluar yang terjadi sebelum ada tagihan.
INSERT INTO tagihan (organisasi_id, kontrak_id, jenis, dari, jumlah, tenggang_hari, denda_per_hari, denda_maks)
SELECT k.organisasi_id, k.id, 'keluar', k.berakhir, p.jumlah - k.jaminan, 0, 0, 0
FROM kontrak k
CROSS JOIN LATERAL (
    SELECT coalesce((SELECT sum(b.biaya) FROM pemeriksaan_barang b WHERE b.kontrak_id = k.id), 0)
         + coalesce((SELECT sum(j.jumlah) FROM potongan_jaminan j WHERE j.kontrak_id = k.id), 0) AS jumlah
) p
WHERE k.status = 'selesai' AND p.jumlah > k.jaminan;
