-- S15 (ADR-19): batas pelanggaran fokus per room dan amnesti per attempt.
-- Hanya menambah kolom dengan bawaan, jadi room dan attempt lama berperilaku
-- seperti sebelumnya (batas 2, tanpa amnesti) dan aman untuk upgrade.sh.

ALTER TABLE rooms
  ADD COLUMN max_focus_violations smallint NOT NULL DEFAULT 2
    CONSTRAINT rooms_max_focus_violations_range CHECK (max_focus_violations BETWEEN 2 AND 10);

-- violation_count tetap total pelanggaran terhitung dan tidak pernah turun.
-- Hitungan aktif (yang dibandingkan dengan batas) = violation_count - violations_forgiven.
ALTER TABLE attempts
  ADD COLUMN violations_forgiven int NOT NULL DEFAULT 0,
  ADD COLUMN amnesty_count int NOT NULL DEFAULT 0,
  ADD CONSTRAINT attempts_violations_forgiven_range
    CHECK (violations_forgiven BETWEEN 0 AND violation_count),
  ADD CONSTRAINT attempts_amnesty_count_nonneg CHECK (amnesty_count >= 0);
