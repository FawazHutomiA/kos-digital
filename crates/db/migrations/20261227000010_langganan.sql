-- Langganan SaaS: paket setiap kos, tagihannya, admin platform, dan akses bantuan.

CREATE TYPE paket AS ENUM ('gratis', 'dasar', 'pro');
CREATE TYPE status_faktur AS ENUM ('menunggu', 'diperiksa', 'lunas', 'batal');
ALTER TYPE jenis_notifikasi ADD VALUE 'langganan';

CREATE TABLE langganan (
    organisasi_id uuid PRIMARY KEY REFERENCES organisasi,
    paket         paket NOT NULL,
    -- Masa coba memakai paket Pro tanpa tagihan.
    coba          boolean NOT NULL,
    -- Hari terakhir yang sudah dibayar atau dicoba. Kosong berarti tanpa batas waktu.
    sampai        date,
    CHECK ((paket = 'gratis') = (sampai IS NULL)),
    CHECK (NOT coba OR paket = 'pro')
);

-- Kos yang sudah ada mendapat waktu lebih panjang, supaya tidak ada yang terkunci mendadak.
INSERT INTO langganan (organisasi_id, paket, coba, sampai)
SELECT id, 'pro', true, (now() AT TIME ZONE 'Asia/Jakarta')::date + 90 FROM organisasi;

-- Setiap kos baru selalu punya langganan, dari jalan mana pun ia dibuat.
CREATE FUNCTION mulai_masa_coba() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    INSERT INTO langganan (organisasi_id, paket, coba, sampai)
    VALUES (NEW.id, 'pro', true, (now() AT TIME ZONE 'Asia/Jakarta')::date + 30);
    RETURN NULL;
END $$;
CREATE TRIGGER mulai_masa_coba AFTER INSERT ON organisasi
    FOR EACH ROW EXECUTE FUNCTION mulai_masa_coba();

CREATE TABLE faktur (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    nomor         bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    paket         paket NOT NULL CHECK (paket <> 'gratis'),
    bulan         smallint NOT NULL CHECK (bulan BETWEEN 1 AND 12),
    -- Jumlah kamar saat tagihan dibuat.
    kamar         integer NOT NULL CHECK (kamar >= 0),
    harga         bigint NOT NULL CHECK (harga > 0),
    -- Sisa paket lama yang belum terpakai saat naik paket.
    potongan      bigint NOT NULL DEFAULT 0 CHECK (potongan BETWEEN 0 AND harga),
    status        status_faktur NOT NULL DEFAULT 'menunggu',
    -- Nama pemilik rekening, supaya transfernya mudah dicari.
    pengirim      text CHECK (length(pengirim) BETWEEN 1 AND 100),
    -- Alasan admin bila transfernya tidak ditemukan.
    catatan       text CHECK (length(catatan) BETWEEN 1 AND 300),
    dibuat_oleh   uuid NOT NULL REFERENCES pengguna,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    lunas_pada    timestamptz,
    dari          date,
    sampai        date,
    CHECK ((status = 'lunas') = (lunas_pada IS NOT NULL)),
    CHECK ((status = 'lunas') = (dari IS NOT NULL AND sampai IS NOT NULL)),
    CHECK (status <> 'diperiksa' OR pengirim IS NOT NULL)
);
CREATE INDEX ON faktur (organisasi_id, id DESC);
CREATE INDEX ON faktur (id) WHERE status = 'diperiksa';
-- Satu kos hanya punya satu tagihan yang belum selesai.
CREATE UNIQUE INDEX faktur_terbuka ON faktur (organisasi_id) WHERE status IN ('menunggu', 'diperiksa');

-- ── Admin platform ──────────────────────────────────────────────────────────

CREATE TABLE admin_platform (
    pengguna_id uuid PRIMARY KEY REFERENCES pengguna,
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE pengaturan_platform (
    satu        boolean PRIMARY KEY DEFAULT true CHECK (satu),
    -- Cara membayar langganan. Kosong berarti langganan belum dibuka.
    cara_bayar  text NOT NULL DEFAULT '' CHECK (length(cara_bayar) <= 500)
);
INSERT INTO pengaturan_platform DEFAULT VALUES;

CREATE TABLE log_platform (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    admin_id      uuid NOT NULL REFERENCES pengguna,
    organisasi_id uuid REFERENCES organisasi,
    aksi          text NOT NULL,
    sasaran       text NOT NULL,
    waktu         timestamptz NOT NULL DEFAULT now()
);

-- ── Akses bantuan ───────────────────────────────────────────────────────────

CREATE TABLE izin_bantuan (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    diberikan_oleh uuid NOT NULL REFERENCES pengguna,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    sampai        timestamptz NOT NULL,
    dicabut_pada  timestamptz,
    UNIQUE (organisasi_id, id),
    CHECK (sampai > dibuat_pada AND sampai <= dibuat_pada + interval '3 days')
);

-- Satu baris untuk setiap permintaan admin. Aplikasi tidak bisa mengubahnya.
CREATE TABLE akses_bantuan (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    izin_id       uuid NOT NULL,
    admin_id      uuid NOT NULL REFERENCES pengguna,
    -- Disalin, karena kos tidak bisa membaca akun di luar anggotanya.
    admin         text NOT NULL,
    rute          text NOT NULL,
    jalur         text NOT NULL,
    waktu         timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (organisasi_id, izin_id) REFERENCES izin_bantuan (organisasi_id, id)
);
CREATE INDEX ON akses_bantuan (organisasi_id, id DESC);

ALTER TABLE langganan ENABLE ROW LEVEL SECURITY;
ALTER TABLE faktur ENABLE ROW LEVEL SECURITY;
ALTER TABLE admin_platform ENABLE ROW LEVEL SECURITY;
ALTER TABLE pengaturan_platform ENABLE ROW LEVEL SECURITY;
ALTER TABLE log_platform ENABLE ROW LEVEL SECURITY;
ALTER TABLE izin_bantuan ENABLE ROW LEVEL SECURITY;
ALTER TABLE akses_bantuan ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON langganan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON faktur TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON izin_bantuan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON akses_bantuan TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Paket dan pelunasan hanya bisa diubah di luar ruang pelanggan.
GRANT SELECT ON langganan TO kos_aplikasi;
GRANT SELECT ON faktur TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (dicabut_pada) ON izin_bantuan TO kos_aplikasi;
GRANT SELECT ON akses_bantuan TO kos_aplikasi;
