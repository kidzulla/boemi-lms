-- S2: master data & akun super admin. Hanya menambah (CLAUDE.md).

-- NISN wajib untuk siswa, tepat 10 digit, unik di antara siswa aktif maupun
-- nonaktif (docs/TRD.md 4). Bentrok dipetakan ke VALIDATION_ERROR field nisn.
CREATE UNIQUE INDEX users_nisn_student
  ON users (nisn) WHERE role = 'student' AND nisn IS NOT NULL;

-- Nama kelas/mapel dibandingkan tanpa peka huruf besar (docs/TRD.md 6.10);
-- unique constraint lama (peka huruf besar) tetap ada dan tidak bertentangan.
CREATE UNIQUE INDEX classes_year_name_ci ON classes (academic_year, lower(name));
CREATE UNIQUE INDEX subjects_name_ci     ON subjects (lower(name));

-- Urutan "baru saja ditambahkan" di tabel admin.
ALTER TABLE classes  ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
ALTER TABLE subjects ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();

-- Pencarian siswa/guru berdasarkan nama (ILIKE) tetap cukup dengan seq scan
-- di skala satu sekolah; indeks nisn membantu pencarian NISN persis.
CREATE INDEX users_role_status ON users (role, status);
