-- ADR-14: NISN unik hanya di antara siswa AKTIF. Akun dobel atau salah input
-- cukup dinonaktifkan dan NISN-nya bisa dipakai akun yang benar; tidak ada
-- fitur hapus akun. Aturan ini lebih longgar dari 0003, jadi data lama selalu
-- lolos saat upgrade. Nama index dipertahankan karena dipetakan ke pesan
-- field `nisn` di layanan admin.
DROP INDEX users_nisn_student;

CREATE UNIQUE INDEX users_nisn_student
  ON users (nisn) WHERE role = 'student' AND status = 'active' AND nisn IS NOT NULL;
