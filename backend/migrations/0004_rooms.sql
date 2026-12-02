-- S3: guru menyusun room & soal. Hanya menambah (CLAUDE.md).

-- Urutan "terakhir diubah" di daftar room guru.
ALTER TABLE rooms ADD COLUMN updated_at timestamptz NOT NULL DEFAULT now();

-- Posisi opsi unik per soal; opsi diganti utuh saat soal diubah (room Draf).
CREATE UNIQUE INDEX question_options_position ON question_options (question_id, position);

-- Catatan setiap gambar hasil pipeline kompresi (docs/TRD.md 6.9) agar
-- `image_key` di soal/opsi hanya boleh merujuk kunci hasil POST /uploads/images.
-- Kunci = prefiks jenis + SHA-256 isi, jadi gambar yang sama tidak tersimpan
-- dua kali. Pembersihan gambar yatim dikerjakan ops (S9).
CREATE TABLE images (
  key         text PRIMARY KEY,
  kind        text NOT NULL CHECK (kind IN ('question')),
  thumb_key   text NOT NULL,
  width       int NOT NULL,
  height      int NOT NULL,
  bytes       int NOT NULL,
  uploaded_by uuid NOT NULL REFERENCES users(id),
  created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX images_uploaded_by ON images (uploaded_by, created_at);
