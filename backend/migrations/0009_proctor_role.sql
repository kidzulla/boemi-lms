-- S10, ADR-15: peran Pengawas. Hanya menambah nilai enum; file sendiri karena
-- nilai enum baru tidak boleh dipakai di transaksi yang sama dengan
-- ADD VALUE. Akun pengawas berbentuk seperti akun guru: tanpa nisn/class_id
-- (CHECK di 0001 sudah menjaganya), tanpa pengampu, tanpa room.
ALTER TYPE user_role ADD VALUE IF NOT EXISTS 'proctor';
