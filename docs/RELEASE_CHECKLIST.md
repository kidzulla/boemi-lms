# Checklist Rilis Boemi LMS

Dipakai setiap kali akan menerbitkan tag `vX.Y.Z` (slice S9, `docs/TRD.md` 14). Bagian **otomatis** dijalankan CI; bagian **manual** butuh server dan perangkat sungguhan dan hasilnya dicatat di tabel paling bawah sebelum tag dibuat.

## 1. Otomatis (CI)

| Pemeriksaan | Di mana | Perintah lokal |
| --- | --- | --- |
| fmt, clippy, sqlx, nextest, audit, deny, kontrak OpenAPI | job `backend` | `make lint && make test` |
| Uji kebocoran: kunci jawaban & nilai sebelum ditutup, `ROOM_UNAVAILABLE` identik | `backend/api/tests/release_leak.rs` (+ tes per slice) | `cd backend && cargo nextest run --test release_leak` |
| tsc, eslint, prettier, vitest, build | job `frontend` | `make lint-frontend test-frontend` |
| Skrip install/upgrade/backup/restore (stub docker) + shellcheck | job `infra` | `make lint-infra test-infra` |
| Halaman ujian < 150 KB gzip (TRD 8) | job `budget` (wajib untuk rilis) | `cd frontend && pnpm size:exam` |
| E2E Playwright viewport HP di stack Docker hasil `install.sh` | job `e2e` (push ke main) | `infra/scripts/ci/e2e.sh dist/boemi-vX.Y.Z.zip` |
| Image amd64 + arm64 ke ghcr.io | job `images` (arm64 hanya saat tag `v*.*.*`; push ke `main` hanya amd64) | `make release-image` |
| Paket rilis, uji upgrade dari rilis sebelumnya + backup/restore + rollback, GitHub Release | job `release` (tag) | `infra/scripts/ci/upgrade-test.sh lama.zip baru.zip` |

## 2. Manual: instalasi bersih di VPS 2 vCPU / 2 GB

Oleh orang yang **bukan** developer Boemi LMS, hanya berbekal `docs/INSTALL.md` dari paket rilis (demo S9):

- [ ] VPS kosong Ubuntu 24.04, 2 vCPU / 2 GB / 40 GB, domain uji mengarah ke IP-nya.
- [ ] Ikuti INSTALL.md bagian 3–5 tanpa bertanya ke developer. Catat setiap langkah yang membingungkan.
- [ ] Wizard setup selesai, super admin bisa login; `/setup` menolak dibuka lagi.
- [ ] Super admin membuat kelas, mapel, 1 guru, 3 siswa; guru membuat room 5 soal (1 bergambar) dan mengaktifkannya; 3 siswa mengerjakan dari HP; guru menutup room; nilai tampil dan rekap `.xlsx` terunduh dan bisa dibuka di Excel/WPS.
- [ ] Ekstrak paket versi berikutnya (atau tag kandidat lain), jalankan `upgrade.sh` (bagian 9): ditolak saat room Aktif, berhasil setelah ditutup, data tetap.
- [ ] `restore.sh` dari backup sebelum upgrade (bagian 8) mengembalikan data; rollback `--version` berjalan.
- [ ] Hardening bagian 11 diterapkan; `ss -tlnp` hanya menunjukkan 22, 80, 443 terbuka ke publik.
- [ ] Uptime monitor `/health` terpasang dan memberi alert saat `docker compose stop app`.
- [ ] Menu Sistem menampilkan versi, backup terakhir setelah `./backup.sh`, dan sisa disk yang sama dengan `df -h /`.
- [ ] Setelah GitHub Release terbit: `curl -sL https://github.com/<repo>/releases/latest/download/latest.json` menampilkan versi itu (kanal rilis harus publik), dan menu Sistem instalasi versi sebelumnya menampilkan "Versi X tersedia" (cache 24 jam; restart `app` untuk cek ulang).

## 3. Manual: load test di server spek minimum

Ikuti `loadtest/README.md` (server uji 2 vCPU / 2 GB + VPS k6 terpisah). Lulus bila semua threshold k6 hijau:

| Metrik (TRD 8) | Target |
| --- | --- |
| Autosave p95 | < 100 ms |
| Mulai/lanjut p95 | < 300 ms |
| Submit p95 | < 300 ms |
| Autosave berkelanjutan | ± 150 req/detik, error < 1% |
| Lonjakan Mulai | ± 100 req/detik |
| Tutup room 500 attempt | tanpa error, semua terkirim < 30 detik |
| Server | CPU rata-rata < 70%, RAM < 85%, `boemi_autosubmit_lag_seconds` < 30 |

## 4. Manual: HP Android kelas bawah (mode fokus)

Perangkat: Android Go / RAM ≤ 2 GB, Chrome versi terbaru, sinyal 4G biasa (bukan Wi-Fi kantor).

- [ ] Login siswa, masuk room, mulai ujian; halaman ujian terbuka < 5 detik di 4G.
- [ ] **Notifikasi biasa** (WhatsApp/SMS masuk, banner heads-up muncul lalu hilang tanpa disentuh): **tidak** ada peringatan pelanggaran. Ulangi 5×.
- [ ] Tarik panel notifikasi sebentar (< 2 detik) lalu tutup: tidak dihitung (ambang `FOCUS_BLUR_THRESHOLD_MS` 2000).
- [ ] Pindah ke aplikasi lain > 2 detik: peringatan pelanggaran ke-1 tampil; kedua kali → ujian terkirim otomatis dengan alasan pelanggaran fokus.
- [ ] Layar mati sendiri (timeout layar) lalu dinyalakan: catat perilakunya (dihitung atau tidak) di tabel; ini perilaku yang perlu diketahui guru.
- [ ] Mode pesawat 1 menit saat menjawab: jawaban antre, terkirim saat online, timer tetap benar.
- [ ] Putar layar, keyboard muncul, panggilan telepon masuk: catat hasilnya.

## 4a. Manual: eval kualitas template soal AI (hanya bila `prompt_version` baru)

Wajib untuk rilis yang memuat versi template atau skema AI baru, termasuk `soal-pg-v2` pertama di v1.3.0 (`docs/TRD.md` 6.14). **Memanggil API berbayar dengan key pengembang; tidak pernah dijalankan CI.** Cara dan format di `docs/releases/README.md`.

- [ ] `cargo run --bin ai-eval -- … --confirm-paid-api` dijalankan ke adapter Anthropic dan ke minimal satu provider kompatibel OpenAI, 3 kali per kasus.
- [ ] Generate lolos skema pada percobaan pertama ≥ 95% per adapter.
- [ ] Ketiga isian nakal diblokir atau diperingatkan di 3 dari 3 percobaan.
- [ ] Guru menilai sampel: kunci jawaban benar ≥ 90%.
- [ ] Hasil dicatat di `docs/releases/vX.Y.Z/ai-eval-summary.md` dan satu baris di tabel bagian 6.
- [ ] Khusus `soal-pg-v3` (gambar soal, S20, `docs/TRD.md` 6.16): eval dijalankan dengan `--figures <folder>` supaya gambar hasil raster ikut dinilai guru. Ambang K14: soal bergambar lolos pemeriksaan dan raster ≥ 90% pada percobaan pertama; gambar sesuai soal dan kunci menurut guru ≥ 90% sampel; label terbaca di layar HP selebar 360 px. Kasus tanpa gambar tetap memenuhi ambang di atas. Selama butir ini belum lulus, sakelar "Izinkan AI membuat gambar soal" dibiarkan mati di instalasi sekolah (bawaannya memang mati), dan permintaan tanpa gambar tetap memakai prompt dan skema yang sama persis dengan `soal-pg-v2`.

## 5. Pekerjaan pasca-rilis yang sudah diputuskan

- **Batas login per IP dimatikan sementara (penyimpangan dari TRD 5, keputusan user S9: "Jangan ada batasan terlebih dahulu").** `LOGIN_RATE_LIMIT_PER_MINUTE=0`; hanya kunci akun (10 salah → 15 menit) yang aktif. **Putuskan ulang sebelum produksi**: mis. batas per IP yang longgar (≥ 60/menit), batas per username, atau CAPTCHA tanpa layanan luar. Ubah bawaan di `.env.example` + TRD 5 bila diputuskan.

- Pembersihan gambar yatim (baris `images` + file WebP yang tidak dirujuk soal/profil mana pun): ditunda setelah rilis pertama (keputusan user, S9). Selama belum ada, pantau sisa disk di menu Sistem.
- **Load test 1.1.0 dilewati (keputusan user, 2026-11-22: belum ada infrastruktur VPS uji + VPS k6).** Target TRD 8 dengan 1.000 siswa + 50 dashboard pengawas SSE (S13) belum dibuktikan di server 2 vCPU / 2 GB. Pengaman yang ada: `MONITOR_MAX_STREAMS` (bawaan 200, penuh → klien polling 10 detik) dan fallback polling bila SSE gagal. Selama belum diuji: pantau sekolah pertama yang memakai 1.1.0 saat ujian besar (`docker stats`, metrik `/metrics`, keluhan lambat). Jalankan `loadtest/README.md` begitu VPS uji tersedia dan isi bagian 6.
- **Eval kualitas template soal AI 1.3.0 dilewati (keputusan user, 2026-12-01: "Lewati, rilis saja").** `soal-pg-v2` dirilis tanpa bagian 4a: tingkat lolos skema pada percobaan pertama, penanganan isian nakal, dan ketepatan kunci jawaban menurut guru belum pernah diukur terhadap provider sungguhan. Pengaman yang ada: output AI selalu divalidasi server terhadap skema, dan draf baru menjadi soal setelah guru meninjau, menerima, dan menyimpan. Selama belum dievaluasi: minta guru memeriksa kunci jawaban setiap draf dan laporkan soal yang salah. Jalankan `docs/releases/README.md` begitu API key pengembang dan guru penilai tersedia, lalu isi bagian 6.
- **Eval kualitas gambar soal AI 2.1.0 dilewati (keputusan user, 2026-12-14: "Lewati, sakelar mati").** `soal-pg-v3` dirilis tanpa bagian 4a: bagian soal bergambar yang lolos pemeriksaan dan raster, kesesuaian gambar dengan soal dan kunci, serta keterbacaan label di layar HP belum pernah diukur terhadap provider sungguhan. Pengaman yang ada: sakelar "Izinkan AI membuat gambar soal" mati secara bawaan dan **dibiarkan mati** di instalasi sekolah sampai eval lulus; permintaan tanpa gambar mengirim prompt dan skema yang sama persis dengan `soal-pg-v2` (ada tesnya); SVG dari AI selalu diperiksa dengan daftar izin dan dirasterkan server. Jalankan `docs/releases/README.md` dengan `--figures` begitu API key pengembang dan guru penilai tersedia, lalu isi bagian 6.
- Retensi partisi `audit_logs` lama (ekspor ke backup lalu hapus, TRD 8): belum ditetapkan; partisi bulanan baru sudah dibuat otomatis.

## 6. Catatan hasil (isi sebelum membuat tag)

| Tanggal | Versi | Bagian | Hasil | Bukti / catatan | Oleh |
| --- | --- | --- | --- | --- | --- |
| | | 2. Instalasi VPS | | | |
| 2026-11-22 | 1.1.0 | 3. Load test | **Dilewati** | Belum ada VPS uji 2 vCPU / 2 GB dan VPS k6; risiko diterima user, lihat bagian 5 | user |
| 2026-12-01 | 1.3.0 | 4a. Eval template soal AI | **Dilewati** | Belum ada API key pengembang dan guru penilai; risiko diterima user, lihat bagian 5 | user |
| 2026-12-02 | 2.0.0 | 2. Instalasi VPS dan `INSTALL.md` 9.1 (pindah dari Quiziz) | **Sebagian** | Job `mirror`, e2e, dan uji upgrade & restore lulus saat tag (run rilis di repo publik); image `boemi-api`/`boemi-web` 2.0.0 bisa ditarik tanpa login dan `latest.json` menunjuk 2.0.0. `INSTALL.md` 9.1 dijalankan di satu server produksi (Quiziz 1.3.0 → 2.0.0, di belakang Nginx host, bukan instalasi baku): jumlah pengguna, room, soal, attempt, dan file gambar sama sebelum dan sesudah; `/health` 2.0.0; `backup.sh` baru dan jadwal hariannya jalan; login super admin dan siswa tercatat berhasil di audit log sesudah pindah. Belum diuji: instalasi bersih di VPS kosong oleh orang di luar tim (butir lain bagian 2) dan jalur 9.1 pada instalasi baku (Caddy memegang 80/443). Temuan: push `main` + tag dalam satu push tidak memulai run tag di repo publik (diperbaiki, PR #28); deploy key mirror harus ditambahkan lewat web UI agar boleh mengubah workflow | Claude + user |
| 2026-12-03 | 2.0.1 | 2. Instalasi VPS | **Tidak diulang** | Rilis tambalan tanpa perubahan kode aplikasi, migrasi, atau skrip instalasi dibanding 2.0.0: hanya mengganti `assets/login-background.jpg` (asal gambar lama tidak bisa dipastikan) dan memperbaiki `mirror-public.sh` agar `main` dan tag di-push terpisah (PR #28, PR #29). Yang baru teruji saat tag: push terpisah itu memulai run rilis di repo publik tanpa campur tangan, serta e2e dan uji upgrade 2.0.0 → 2.0.1 | Claude + user |
| 2026-12-03 | 2.0.2 | 2. Instalasi VPS | **Tidak diulang** | Rilis dokumen: hanya `README.md` baru dan `docs/screenshots/` (PR #31), supaya halaman depan repo publik ikut diperbarui. Tidak ada perubahan kode aplikasi, migrasi, atau skrip dibanding 2.0.1. Perintah unduh di README belum dijalankan di server kosong | Claude + user |
| 2026-12-09 | 2.0.3 | 2. Instalasi VPS dan 4a. Eval template soal AI | **Tidak diulang** | Rilis tambalan berisi kode aplikasi. (1) Generate soal AI tidak lagi gagal 400 pada model Anthropic terbaru (mis. `claude-fable-5-2`): adapter menegosiasikan bentuk permintaan (structured output → tool → prompt saja, juga untuk OpenAI/Gemini/Custom), menyimpan bentuk yang berhasil di kolom baru `ai_config.verified_mode`, dan model yang menolak semua bentuk kini gagal di uji/simpan konfigurasi admin (`model_unsupported`) dengan pesan guru `config_error` (PR #33). (2) Isian dialog Buat soal dengan AI tidak terbawa dari room lain (PR #34). (3) `calamine` 0.39 dan `serde_json` 1.0.157 untuk advisory RustSec (PR #33). Migrasi `0013` hanya menambah kolom nullable; uji upgrade 2.0.2 → 2.0.3 berjalan di CI saat tag. Eval 4a tidak wajib: `prompt_version` dan isi template tidak berubah, hanya bentuk kirimnya. Belum diuji: uji koneksi dan generate dengan provider sungguhan (API berbayar); lakukan di layar admin setelah update terpasang | Claude + user |
| 2026-12-10 | 2.0.4 | 2. Instalasi VPS dan 4a. Eval template soal AI | **Tidak diulang** | Rilis tambalan berisi kode aplikasi: generate soal AI tahan banting untuk semua model dan provider (PR #36). Batas token awal lebih besar dan dinaikkan otomatis bila jawaban terpotong (sampai 32.000), soal utuh dari jawaban terpotong tetap dipakai, permintaan dipecah per 5 soal (3 berjalan bersamaan) dengan satu putaran susulan, parsing per soal yang toleran, 422 dan batas token di atas kemampuan model ditangani, galat di dalam respons 200 dikenali, `AI_TIMEOUT_SECONDS` bawaan 180 per panggilan, dan kode galat baru `output_truncated`. Tanpa migrasi; `prompt_version` dan isi template tidak berubah, jadi eval 4a tidak wajib. Diuji lokal dengan API Anthropic sungguhan (Fable 5.2, Sonnet 5.5, Haiku 5.5; matriks di `docs/uji/generate-tahan-banting/README.md`). Belum diuji dengan provider sungguhan: OpenAI, Gemini, Custom. Microcopy baru di `docs/DESIGN_SYSTEM.md` perlu persetujuan PM | Claude + user |
| 2026-12-14 | 2.1.0 | 2. Instalasi VPS dan 4a. Eval template soal AI | **Dilewati (4a), tidak diulang (2)** | Rilis fitur (PR #38). (1) Saran topik di dialog "Sebagian relevan" bisa diklik dan membuka form dengan topik itu. (2) Gambar pada draf soal AI (S20, ADR-26): mati secara bawaan, sakelar dua tingkat, SVG diperiksa dan dirasterkan server; skema `soal-pg-v3`; migrasi `0014` hanya menambah kolom `ai_config.figures_enabled` (bawaan `false`) dan tabel `ai_generation_images`. (3) Ekspor soal ke `.pdf` dan `.docx` (S21, ADR-27), file dibuat di browser guru; endpoint baru `GET /teacher/school-letterhead`. Eval 4a untuk `soal-pg-v3` **dilewati** atas keputusan user dengan syarat sakelar gambar tetap mati di instalasi sekolah (bagian 5). Diuji sebelum merge: backend 559 tes, frontend 313 tes, dan 24 tes Playwright viewport HP terhadap server lokal dengan provider tiruan (fase A dan B `e2e.sh`, termasuk spec baru `guru-s20` dan `guru-s21`). E2E Docker, build image, dan uji upgrade 2.0.4 → 2.1.0 berjalan di CI saat tag. Belum diuji: gambar dari provider sungguhan; tampilan `.docx` di Word, WPS, dan Google Docs; hasil cetak | Claude + user |
| | | 3. Load test | | p95 autosave / mulai / submit, CPU, RAM | |
| | | 4. HP Android | | Merek/model, versi Android & Chrome | |
