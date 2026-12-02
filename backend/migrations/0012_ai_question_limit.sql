-- Batas jumlah soal per permintaan AI, diatur super admin (keputusan PM
-- 2026-11-29). Bawaan 30 = perilaku sebelum kolom ini ada, jadi instalasi
-- lama tidak berubah saat upgrade. Batas atas 50 = `maxItems` skema
-- `soal-pg-v2`.
ALTER TABLE ai_config
  ADD COLUMN max_questions_per_request smallint NOT NULL DEFAULT 30
    CHECK (max_questions_per_request BETWEEN 1 AND 50);
