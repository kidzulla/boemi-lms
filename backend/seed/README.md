# Seed & fixture (docs/TRD.md 15)

`make seed PROFILE=demo|test|load` menjalankan `cargo run --bin seed -- --profile <profil> --reset`
(binary di `backend/api/src/bin/seed.rs`, logika di `boemi_api::seed`). Seed **menolak jalan di
`APP_ENV=production`** dan mengosongkan semua tabel dulu (`--reset`).

Data deterministik (id UUID v5 dari label tetap), password semua akun `boemi-dev`:

| Profil | Isi (S2 + S3) |
| --- | --- |
| `demo` | SMP Nusantara 1 lengkap (profil, warna `#1f5c4a`, teks sambutan), `superadmin`, 4 guru (`guru.mtk`, `guru.ipa`, `guru.bindo`, `guru.bing`), 3 kelas (7A, 7B, 8A), 4 mapel, pengampu lengkap, 30 siswa per kelas (`siswa.7a.01` …); per guru 2 room (Draf "Ulangan Harian 1 …" dan Aktif "Penilaian Tengah Semester …") berisi 10 soal, 2 di antaranya bergambar |
| `test` | 1 sekolah minimal, 2 guru, 1 kelas, 3 siswa; 1 room Draf per guru berisi 5 soal |
| `load` | 30 kelas × 34 siswa (1.020 siswa), 4 guru, 4 mapel, 30 room Aktif berisi 40 soal |

Room Ditutup beserta attempt/nilai menyusul di S7. Room ID seed deterministik (xorshift dari label),
`status = active` diset langsung di tabel (bukan lewat endpoint aktivasi S4).

Fixture soal ada di `questions/<mapel>.json` (format `docs/TRD.md` 15: `body`, `image`, `options`,
`answer`) dan gambar contoh di `images/`; keduanya di-embed ke binary (`include_str!`/`include_bytes!`)
sehingga seed jalan di dalam image rilis. Gambar diproses lewat pipeline kompresi sungguhan
(`ImageProcessor::process_question`) ke `IMAGE_STORAGE_DIR/questions/<sha256>/{full,thumb}.webp`.
Soal contoh ditulis sendiri; jangan menyalin soal ujian resmi atau bank soal berhak cipta.
