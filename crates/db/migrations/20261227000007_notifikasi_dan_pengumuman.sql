-- Kotak masuk, pengingat tagihan, push, dan pengumuman.

CREATE TYPE jenis_notifikasi AS ENUM ('tagihan', 'pembayaran', 'keluhan', 'pengumuman');

ALTER TABLE properti
    -- Hari pengingat dihitung dari jatuh tempo, negatif berarti sebelumnya.
    -- Kosong berarti tanpa pengingat.
    ADD COLUMN ingatkan_hari smallint[] NOT NULL DEFAULT '{-7,-1,0,3}'
        CHECK (ingatkan_hari <@ '{-14,-7,-3,-1,0,1,3,7,14}'::smallint[]),
    -- Jam di lokasi kos.
    ADD COLUMN ingatkan_jam smallint NOT NULL DEFAULT 8 CHECK (ingatkan_jam BETWEEN 6 AND 20);
GRANT UPDATE (ingatkan_hari, ingatkan_jam) ON properti TO kos_aplikasi;

-- Email hanya dikirim bila push tidak sampai.
ALTER TABLE pengguna ADD COLUMN kabar_email boolean NOT NULL DEFAULT true;

CREATE TABLE pengumuman (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    properti_id   uuid NOT NULL,
    kunci         uuid NOT NULL,
    judul         text NOT NULL CHECK (length(judul) BETWEEN 1 AND 100),
    isi           text NOT NULL CHECK (length(isi) BETWEEN 1 AND 1000),
    dibuat_oleh   uuid NOT NULL REFERENCES pengguna,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    ditarik_pada  timestamptz,
    UNIQUE (organisasi_id, id),
    UNIQUE (organisasi_id, kunci),
    FOREIGN KEY (organisasi_id, properti_id) REFERENCES properti (organisasi_id, id)
);
CREATE INDEX ON pengumuman (organisasi_id, properti_id, id DESC);

-- Kotak masuk. Push dan email hanya salinannya.
CREATE TABLE notifikasi (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    pengguna_id   uuid NOT NULL REFERENCES pengguna,
    jenis         jenis_notifikasi NOT NULL,
    -- Penjaga terakhir terhadap kabar ganda bila jadwal terpanggil dua kali.
    kunci         text NOT NULL,
    judul         text NOT NULL CHECK (length(judul) BETWEEN 1 AND 200),
    isi           text NOT NULL CHECK (length(isi) BETWEEN 1 AND 1000),
    -- Halaman di dalam kos ini, misalnya /tagihan.
    tujuan        text NOT NULL CHECK (tujuan ~ '^(/[a-z0-9-]+)+$'),
    pengumuman_id uuid,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    dibaca_pada   timestamptz,
    -- Pengiriman salinannya. Kabar yang diambil tetapi tidak selesai dicoba lagi.
    diambil_pada  timestamptz,
    selesai_pada  timestamptz,
    percobaan     smallint NOT NULL DEFAULT 0,
    UNIQUE (organisasi_id, pengguna_id, kunci),
    FOREIGN KEY (organisasi_id, pengumuman_id) REFERENCES pengumuman (organisasi_id, id)
);
CREATE INDEX ON notifikasi (organisasi_id, pengguna_id, id DESC);
CREATE INDEX ON notifikasi (dibuat_pada) WHERE selesai_pada IS NULL;

-- Satu browser yang masuk punya satu langganan. Karena menempel pada sesinya,
-- perangkat yang keluar atau dikeluarkan langsung berhenti menerima push.
CREATE TABLE langganan_push (
    sesi_id     uuid PRIMARY KEY REFERENCES sesi ON DELETE CASCADE,
    pengguna_id uuid NOT NULL REFERENCES pengguna ON DELETE CASCADE,
    alamat      text NOT NULL UNIQUE CHECK (length(alamat) <= 2000),
    p256dh      bytea NOT NULL CHECK (octet_length(p256dh) = 65),
    auth        bytea NOT NULL CHECK (octet_length(auth) = 16),
    dibuat_pada timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON langganan_push (pengguna_id);

-- Kunci pengenal server untuk layanan push, dibuat sekali oleh API.
CREATE TABLE kunci_push (
    tunggal boolean PRIMARY KEY DEFAULT true CHECK (tunggal),
    pkcs8   bytea NOT NULL,
    publik  bytea NOT NULL CHECK (octet_length(publik) = 65)
);

-- Dua tabel terakhir tidak pernah dibaca lewat peran kos_aplikasi.
ALTER TABLE pengumuman ENABLE ROW LEVEL SECURITY;
ALTER TABLE notifikasi ENABLE ROW LEVEL SECURITY;
ALTER TABLE langganan_push ENABLE ROW LEVEL SECURITY;
ALTER TABLE kunci_push ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON pengumuman TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON notifikasi TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
GRANT SELECT, INSERT, UPDATE (ditarik_pada) ON pengumuman TO kos_aplikasi;
GRANT SELECT, INSERT, DELETE, UPDATE (dibaca_pada) ON notifikasi TO kos_aplikasi;
