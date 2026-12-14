-- S20 (ADR-26, docs/TRD.md 6.16): diagram pada draf soal AI. Hanya menambah.

-- Sakelar super admin (K10). Bawaan mati, jadi instalasi lama tidak berubah
-- perilakunya saat upgrade: guru baru melihat pilihan "Sertakan gambar bila
-- perlu" setelah super admin menyalakannya di halaman Asisten AI.
ALTER TABLE ai_config
  ADD COLUMN figures_enabled boolean NOT NULL DEFAULT false;

-- Gambar hasil raster yang dibuat untuk satu permintaan AI (K16). Kunci gambar
-- adalah SHA-256 isinya, jadi dua permintaan bisa menghasilkan kunci yang
-- sama; tabel ini mencatat siapa saja yang masih memakainya. Setelah draf
-- sebuah permintaan dikosongkan (disimpan, dibuang, kedaluwarsa, gagal, atau
-- dibatalkan), housekeeping menghapus barisnya di sini, lalu menghapus gambar
-- yang tidak lagi dirujuk permintaan lain, soal, atau opsi.
CREATE TABLE ai_generation_images (
  generation_id uuid NOT NULL REFERENCES ai_generations(id) ON DELETE CASCADE,
  image_key     text NOT NULL REFERENCES images(key) ON DELETE CASCADE,
  created_at    timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (generation_id, image_key)
);
CREATE INDEX ai_generation_images_key ON ai_generation_images (image_key);
