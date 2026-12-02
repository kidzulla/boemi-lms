-- S6: ketahanan ujian. Hanya menambah (CLAUDE.md).

-- Daftar pelanggaran per attempt (rekap guru S8, tes S6). Beacon `page_closed`
-- ikut dicatat di sini tetapi TIDAK dihitung ke `violation_count` (keputusan
-- PM S6: reload tidak bisa dibedakan dari menutup tab, PRD 8.2).
CREATE INDEX focus_violations_attempt ON focus_violations (attempt_id, occurred_at);
