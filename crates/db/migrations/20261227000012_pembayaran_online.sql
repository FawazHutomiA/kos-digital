-- Pembayaran online lewat akun Midtrans milik owner, dan pengembalian uang.

ALTER TYPE metode_bayar ADD VALUE 'online';

-- Akun Midtrans milik usaha kosnya sendiri. Uangnya tidak pernah lewat Tom Kos.
CREATE TABLE akun_midtrans (
    id            uuid PRIMARY KEY,
    organisasi_id uuid NOT NULL REFERENCES organisasi,
    -- Akun percobaan (sandbox). Uangnya tidak sungguhan.
    uji           boolean NOT NULL,
    -- Server key, terenkripsi dengan kunci yang tidak ada di database. Dikosongkan
    -- setelah akunnya dilepas dan tidak ada lagi pembayaran yang berjalan.
    kunci         bytea,
    akhiran       text NOT NULL CHECK (length(akhiran) = 4),
    dibuat_oleh   uuid NOT NULL REFERENCES pengguna,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    dilepas_pada  timestamptz,
    -- Midtrans menolak kuncinya, misalnya karena diganti di dasbornya.
    ditolak_pada  timestamptz,
    UNIQUE (organisasi_id, id),
    CHECK (kunci IS NOT NULL OR dilepas_pada IS NOT NULL)
);
CREATE UNIQUE INDEX akun_midtrans_aktif ON akun_midtrans (organisasi_id) WHERE dilepas_pada IS NULL;

ALTER TABLE pembayaran ADD UNIQUE (organisasi_id, id);

CREATE TABLE transaksi_online (
    -- Sekaligus order_id di Midtrans, dan kunci pembayarannya.
    id             uuid PRIMARY KEY,
    organisasi_id  uuid NOT NULL,
    akun_id        uuid NOT NULL,
    -- Kosong untuk percobaan di sandbox, yang tidak pernah masuk pembukuan.
    kontrak_id     uuid,
    jumlah         bigint NOT NULL CHECK (jumlah BETWEEN 1 AND 100000000000),
    status         text NOT NULL DEFAULT 'menunggu'
        CHECK (status IN ('menunggu', 'lunas', 'kedaluwarsa', 'batal', 'gagal')),
    -- Halaman bayar di Midtrans. Kosong bila pembuatannya terputus.
    alamat         text,
    kedaluwarsa    timestamptz NOT NULL,
    -- Misalnya "QRIS" atau "VA BCA".
    cara           text CHECK (length(cara) <= 40),
    bisa_kembali   boolean NOT NULL DEFAULT false,
    dibuat_oleh    uuid NOT NULL REFERENCES pengguna,
    dibuat_pada    timestamptz NOT NULL DEFAULT now(),
    lunas_pada     timestamptz,
    diperiksa_pada timestamptz,
    pembayaran_id  uuid UNIQUE,
    -- Catatan kita dan Midtrans tidak cocok, dan tidak bisa dibetulkan sendiri.
    selisih        text CHECK (selisih IN ('jumlah_beda', 'tidak_ada', 'kembali_beda')),
    -- Jumlah menurut Midtrans saat selisihnya ditemukan.
    jumlah_midtrans bigint,
    -- Owner sudah membereskannya, jadi tidak ditandai lagi.
    selisih_selesai_pada timestamptz,
    CHECK ((status = 'lunas' AND kontrak_id IS NOT NULL) = (pembayaran_id IS NOT NULL)),
    CHECK ((status = 'lunas') = (lunas_pada IS NOT NULL)),
    FOREIGN KEY (organisasi_id, akun_id) REFERENCES akun_midtrans (organisasi_id, id),
    FOREIGN KEY (organisasi_id, kontrak_id) REFERENCES kontrak (organisasi_id, id),
    FOREIGN KEY (organisasi_id, pembayaran_id) REFERENCES pembayaran (organisasi_id, id)
);
CREATE INDEX ON transaksi_online (organisasi_id, kontrak_id);
CREATE INDEX ON transaksi_online (dibuat_pada) WHERE status = 'menunggu';
CREATE INDEX ON transaksi_online (organisasi_id) WHERE selisih IS NOT NULL AND selisih_selesai_pada IS NULL;

-- Uang yang dikembalikan kepada penghuni, sebagian atau seluruhnya.
CREATE TABLE pengembalian (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    organisasi_id uuid NOT NULL,
    pembayaran_id uuid NOT NULL,
    -- Kunci dari pengirim atau dari Midtrans, supaya tidak tercatat dua kali.
    kunci         text NOT NULL CHECK (length(kunci) BETWEEN 1 AND 100),
    jumlah        bigint NOT NULL CHECK (jumlah > 0),
    tanggal       date NOT NULL,
    lewat         text NOT NULL CHECK (lewat IN ('midtrans', 'manual')),
    -- Yang diproses sudah mengurangi pembayarannya, supaya tidak dikembalikan dua kali.
    status        text NOT NULL CHECK (status IN ('diproses', 'selesai', 'gagal')),
    alasan        text NOT NULL CHECK (length(alasan) BETWEEN 1 AND 200),
    -- Kosong bila ditemukan dari catatan Midtrans.
    dibuat_oleh   uuid REFERENCES pengguna,
    dibuat_pada   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (pembayaran_id, kunci),
    FOREIGN KEY (organisasi_id, pembayaran_id) REFERENCES pembayaran (organisasi_id, id)
);
CREATE INDEX ON pengembalian (organisasi_id);

ALTER TABLE akun_midtrans ENABLE ROW LEVEL SECURITY;
ALTER TABLE transaksi_online ENABLE ROW LEVEL SECURITY;
ALTER TABLE pengembalian ENABLE ROW LEVEL SECURITY;
CREATE POLICY milik_organisasi ON akun_midtrans TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON transaksi_online TO kos_aplikasi USING (organisasi_id = organisasi_aktif());
CREATE POLICY milik_organisasi ON pengembalian TO kos_aplikasi USING (organisasi_id = organisasi_aktif());

-- Jumlah dan pemiliknya tidak bisa diubah, dan tidak ada yang bisa dihapus.
GRANT SELECT, INSERT, UPDATE (dilepas_pada, ditolak_pada) ON akun_midtrans TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (status, alamat, cara, bisa_kembali, lunas_pada, diperiksa_pada, pembayaran_id,
                              selisih, jumlah_midtrans, selisih_selesai_pada) ON transaksi_online TO kos_aplikasi;
GRANT SELECT, INSERT, UPDATE (status, tanggal) ON pengembalian TO kos_aplikasi;
