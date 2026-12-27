-- Verifikasi dua langkah, penghapusan data pribadi, dan penutupan kos.

ALTER TYPE jenis_notifikasi ADD VALUE 'data_pribadi';

-- ── Verifikasi dua langkah ──────────────────────────────────────────────────

CREATE TABLE dua_langkah (
    pengguna_id      uuid PRIMARY KEY REFERENCES pengguna ON DELETE CASCADE,
    -- Harus bisa dibaca lagi untuk menghitung kodenya, jadi tidak bisa berupa hash.
    rahasia          bytea NOT NULL CHECK (octet_length(rahasia) = 20),
    dibuat_pada      timestamptz NOT NULL DEFAULT now(),
    -- Kosong sampai pemiliknya membuktikan bahwa aplikasinya menampilkan kode yang benar.
    aktif_pada       timestamptz,
    -- Kode yang sudah dipakai tidak bisa dipakai lagi.
    langkah_terakhir bigint NOT NULL DEFAULT 0
);

-- Untuk pemilik yang kehilangan HP. Yang sudah dipakai langsung dihapus.
CREATE TABLE kode_cadangan (
    pengguna_id uuid NOT NULL REFERENCES dua_langkah ON DELETE CASCADE,
    hash        bytea NOT NULL CHECK (octet_length(hash) = 32),
    PRIMARY KEY (pengguna_id, hash)
);

-- Sesi yang dibuka dengan kode, bukan hanya kata sandi.
ALTER TABLE sesi ADD COLUMN dua_langkah boolean NOT NULL DEFAULT false;

ALTER TABLE dua_langkah ENABLE ROW LEVEL SECURITY;
ALTER TABLE kode_cadangan ENABLE ROW LEVEL SECURITY;

-- ── Penghapusan data pribadi ────────────────────────────────────────────────

-- Barisnya tetap ada, karena riwayat dan keuangan kos menunjuk ke sana. Isinya
-- yang dihapus, sehingga tidak bisa dikaitkan lagi dengan orangnya.
ALTER TABLE pengguna
    ADD COLUMN dihapus_pada timestamptz,
    DROP CONSTRAINT pengguna_check,
    ADD CONSTRAINT pengguna_punya_kontak
        CHECK ((dihapus_pada IS NULL AND num_nonnulls(email, nomor_hp) >= 1)
            OR (dihapus_pada IS NOT NULL AND num_nonnulls(email, nomor_hp) = 0));

ALTER TABLE penghuni
    ALTER COLUMN nomor_hp DROP NOT NULL,
    ADD COLUMN dihapus_pada timestamptz,
    -- Penghuninya sudah menghapus akunnya dan ingin datanya di sini ikut dihapus.
    ADD COLUMN minta_hapus_pada timestamptz,
    ADD CONSTRAINT penghuni_dihapus_tanpa_kontak
        CHECK ((dihapus_pada IS NULL) = (nomor_hp IS NOT NULL)
           AND (dihapus_pada IS NULL OR num_nonnulls(wali_nama, wali_nomor_hp, keanggotaan_id) = 0));

-- ── Penutupan kos ───────────────────────────────────────────────────────────

ALTER TABLE organisasi
    -- Hari semua datanya dihapus. Owner masih bisa membatalkannya sebelum itu.
    ADD COLUMN hapus_pada date,
    ADD COLUMN dihapus_pada timestamptz;
CREATE INDEX ON organisasi (hapus_pada) WHERE hapus_pada IS NOT NULL AND dihapus_pada IS NULL;
GRANT UPDATE (hapus_pada) ON organisasi TO kos_aplikasi;
