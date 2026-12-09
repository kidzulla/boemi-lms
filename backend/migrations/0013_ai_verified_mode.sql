-- Mode permintaan yang terbukti diterima model tersimpan (temuan 2026-12-09:
-- model Anthropic terbaru menolak tool_choice paksa dengan 400). Adapter
-- mencoba mode terkuat dulu (structured output → tool → prompt saja) dan
-- turun bila ditolak; mode yang berhasil disimpan di sini supaya generate
-- berikutnya tidak membayar percobaan yang gagal.
--
-- Hanya menambah kolom nullable: NULL = belum diketahui, adapter mulai dari
-- mode terkuat. Instalasi lama tidak berubah perilakunya saat upgrade selain
-- itu. Nilainya label tetap dari kode (mis. 'anthropic.structured'); label
-- yang tidak dikenal versi aplikasi lain diperlakukan seperti NULL.
ALTER TABLE ai_config
  ADD COLUMN verified_mode text CHECK (char_length(verified_mode) BETWEEN 1 AND 64);
