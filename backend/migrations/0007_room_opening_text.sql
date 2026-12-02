-- Pembukaan room: teks penjelasan opsional dari guru yang tampil di halaman
-- info siswa sebelum Mulai (FR-01, keputusan PM rework area guru).
-- Hanya menambah (CLAUDE.md): kolom nullable, room lama bernilai NULL.
ALTER TABLE rooms
    ADD COLUMN opening_text text CHECK (char_length(opening_text) <= 1000);
