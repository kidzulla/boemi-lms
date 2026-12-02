-- S7: riwayat & nilai siswa. Hanya menambah (CLAUDE.md).

-- Riwayat per siswa (`GET /student/history`): UNIQUE (room_id, student_id)
-- tidak membantu pencarian per siswa.
CREATE INDEX attempts_student ON attempts (student_id, started_at DESC);

-- Status "Tidak mengerjakan": room Ditutup yang kelas sasarannya memuat kelas
-- siswa (ADR-06: kelas sasaran hanya untuk status/rekap, bukan akses).
CREATE INDEX room_target_classes_class ON room_target_classes (class_id);
