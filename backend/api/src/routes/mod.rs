//! One module per backend module (`docs/TRD.md` 3): `auth`, `setup`,
//! `branding`, `admin`, `rooms`, `exam`, `grading`, `reports`, `media`.
//! S0 ships `health`; S1 adds `setup`, `auth` (login/logout/me), `branding`;
//! S2 adds `admin` (master data, akun, profil sekolah); S3 adds `teacher`
//! (room & soal), `media` (upload + URL bertanda tangan), and the student DTOs
//! in `exam`; S5 adds `student` (ujian siswa); S11 adds `monitor` (mode
//! pengawas, read-only).

pub mod admin;
pub mod auth;
pub mod branding;
pub mod exam;
pub mod health;
pub mod media;
pub mod monitor;
pub mod setup;
pub mod student;
pub mod teacher;
