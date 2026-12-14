# CLAUDE.md — Boemi LMS (Modul Kuis & Ujian)

LMS modul ujian pilihan ganda yang dijual sebagai produk **self-hosted dan white-label**: setiap sekolah pembeli memasang satu instalasi di VPS atau cloud miliknya sendiri (**satu instalasi = satu sekolah**, ADR-01). Super admin mengatur identitas sekolah (nama, logo, warna) yang tampil ke guru dan siswa. Guru membuat room + soal, siswa mengerjakan lewat Room ID/link dengan timer server, nilai dihitung otomatis.

## Dokumen (baca sebelum mengerjakan)

| File | Isi | Kapan dibaca |
| --- | --- | --- |
| `docs/TRD.md` | Sumber kebenaran teknis: stack, arsitektur, model data, API, alur, keamanan, ADR, slice, DoD | Selalu; minimal bagian slice yang dikerjakan + bagian yang dirujuk |
| `docs/PRD.md` | Kebutuhan produk (FR-01 s.d. FR-51), user flow, edge case | Saat butuh detail perilaku atau teks |
| `docs/DESIGN_SYSTEM.md` | Token, komponen, spesifikasi halaman ujian, microcopy, routes | Setiap pekerjaan frontend |
| `docs/design-system/tokens.css` | Token Tailwind v4 (`@theme`) | Disalin ke `frontend/src/styles/tokens.css` di S0 |

Jika PRD dan TRD berbeda, **TRD yang berlaku**. Jika TRD diam soal sesuatu yang memengaruhi skema, API, atau keamanan, berhenti dan tanya; jangan mengarang.

## Cara kerja per sesi

1. Satu sesi = satu slice dari `docs/TRD.md` bagian 14 (S0 → S21, berurutan). S0–S9 adalah MVP; S10–S13 adalah fitur pengawas pasca-MVP (peran `proctor`, ADR-15); S14 impor massal siswa (ADR-17); S15 batas pelanggaran fokus per room dan amnesti (ADR-19); S16 (Milestone 1: konfigurasi dan pemakaian AI), S18 (Milestone 2 bagian 1: backend generate soal) dan S19 (Milestone 2 bagian 2: layar guru) asisten AI pembuat soal (ADR-20 BYOK, ADR-22 eksekusi, ADR-23 template dan skema output); S17 rumus LaTeX (ADR-21) **ditunda**, jangan dikerjakan sampai dijadwalkan PM. S20 gambar pada draf soal AI (ADR-26, `docs/TRD.md` 6.16) disetujui dan dikerjakan 2026-12-14; yang masih terbuka untuk S20 ada di catatan implementasinya (`docs/TRD.md` bagian 14). **S16, S18, dan S19 sudah selesai dan di-merge ke `main`** (S16 di PR #19; S18 dan S19 di PR #21; batas jumlah soal per permintaan yang diatur super admin beserta skema `soal-pg-v2` di PR #22), jadi ADR-20, ADR-22, dan ADR-23 berlaku. Yang masih terbuka sebelum rilis yang memuat S20: eval kualitas berbayar untuk `soal-pg-v3` (`docs/RELEASE_CHECKLIST.md` 4a; eval `soal-pg-v2` dulu dilewati). S21 ekspor soal ke kertas `.pdf` dan `.docx` (ADR-27, file dibuat di browser guru). Jangan mengerjakan slice berikutnya.
2. Baca acceptance criteria slice itu, lalu buat rencana singkat (file yang disentuh, migrasi, endpoint, komponen) sebelum menulis kode.
3. Kunci kontrak dulu: migrasi SQL + DTO/route dengan anotasi `utoipa` → `make openapi` → baru implementasi backend dan frontend.
4. Tulis tes untuk logika `domain` dan tes integrasi untuk setiap endpoint baru.
5. Selesai = semua checklist slice + Definition of Done (`docs/TRD.md` 16.5) lulus. Laporkan apa yang belum selesai secara jujur.

## Stack (jangan diganti tanpa ADR baru)

- Backend: Rust stable (versi di `rust-toolchain.toml`), Axum 0.8, Tokio, Tower, SQLx (PostgreSQL, query diperiksa saat compile), `utoipa`, `argon2`, `moka`, `tower_governor`, `image` + `fast_image_resize` + `webp` (libwebp) untuk kompresi gambar, `uuid` v7, `time`, `thiserror`. Tambahan S9: `reqwest` (rustls, `default-features` mati, tanpa OpenSSL) hanya untuk satu panggilan cek versi baru di `/admin/system`, dan `rustix` (`statvfs`) untuk membaca sisa disk. Tambahan S16 (ADR-20): `reqwest` yang sama juga untuk memanggil provider AI pilihan sekolah, plus crate AEAD Rust murni `chacha20poly1305` untuk enkripsi API key. Tambahan S18 (ADR-22): `tokio-util` hanya untuk `CancellationToken`. Tambahan S20 (ADR-26): `resvg` (Rust murni, hanya fitur `text`) untuk merasterkan diagram dari AI, `roxmltree` untuk memeriksanya, dan font DejaVu Sans yang dibundel di binary (`backend/infra/assets/fonts/`).
- Database: PostgreSQL 16+, **single-tenant tanpa RLS** (satu database = satu sekolah). **Tidak ada Redis**, tidak ada ORM.
- Frontend: React 19 + TypeScript + Vite (SPA), TanStack Router & Query, Tailwind CSS v4, shadcn/ui, tipe API dari `openapi-typescript`. Theming sekolah lewat CSS variables saat runtime (ADR-10). Usulan S17 (ADR-21, **ditunda**): KaTeX untuk rumus, dimuat dinamis hanya untuk room berisi rumus, tanpa CDN; jangan ditambahkan sebelum S17 dijadwalkan. Tambahan S21 (ADR-27): `pdfmake` dan `docx` hanya untuk ekspor soal ke kertas, dimuat dinamis saat guru mengekspor (tidak boleh masuk bundel halaman ujian), dengan huruf Tinos (Apache-2.0) di `frontend/src/assets/fonts/tinos/` untuk PDF dan DejaVu Sans di `frontend/src/assets/fonts/dejavu/` sebagai huruf cadangan simbol.
- Infra: server milik pembeli, minimum 2 vCPU / 2 GB RAM / 40 GB, Docker Compose dengan tiga layanan (`web` Caddy, `app` Rust, `db` Postgres). Image multi-arsitektur dibangun di CI; pembeli tidak compile Rust (ADR-09).
- Distribusi: paket rilis `boemi-vX.Y.Z.zip` berisi `docker-compose.yml`, `.env.example`, `Caddyfile`, `install.sh`, `upgrade.sh`, `backup.sh`, `restore.sh`, `docs/INSTALL.md`, plus arsip source code.

## Struktur repo (target)

```
backend/            Cargo workspace
  api/              binary Axum: router, extractor auth/peran, handler
  domain/           logika bisnis murni (status room, penilaian, pelanggaran), tanpa I/O
  infra/            repository SQLx, ImageStore (disk lokal; cloud storage di fase berikut)
  worker/           sweeper auto-submit & job latar
  migrations/       file SQL sqlx (0001_init.sql dari TRD 12.3)
  seed/             fixture soal JSON + gambar
  tests/support/    builder fixture
frontend/
  src/components/ui/  komponen design system
  src/styles/tokens.css
contracts/openapi.yaml   dibangkitkan, di-commit
infra/              Caddyfile, skrip install/upgrade/backup/restore, docs/INSTALL.md
docs/
```

## Perintah

```bash
cp .env.example .env && make dev   # jalankan semua via docker compose
make test                          # cargo nextest + vitest
make lint                          # fmt, clippy -D warnings, tsc, eslint
make openapi                       # generate contracts/openapi.yaml + tipe FE
make seed PROFILE=demo             # profil: demo | test | load
make release-image                 # build image sendiri (mesin RAM >= 8 GB)
```

Makefile, `.env.example`, `docker-compose.yml`, dan `rust-toolchain.toml` dibuat di S0 persis seperti `docs/TRD.md` 16.1–16.3.

### Bersihkan build Rust di worktree

Setiap worktree sesi (`.claude/worktrees/*`) punya `backend/target` sendiri, sekitar 4 GB setelah satu kali build atau test. Setelah pekerjaan di worktree selesai (PR dibuka atau di-merge, atau sesi berakhir), jalankan `cargo clean` di folder `backend/` worktree itu. Jangan menjalankannya saat build atau test masih berjalan, dan jangan di checkout utama kecuali diminta.

## Aturan yang tidak boleh dilanggar

- **Single-tenant (ADR-01):** satu instalasi = satu sekolah. Jangan menambah kolom `school_id`, RLS, `TenantCtx`, atau logika multi-sekolah apa pun.
- **Hak akses:** RBAC lewat extractor Axum (`RequireRole<…>`) + pengecekan kepemilikan (mis. `rooms.teacher_id = user.id`) di layer service, bukan di handler.
- **Kunci jawaban:** `is_correct` tidak pernah ada di DTO siswa. DTO siswa adalah struct terpisah, bukan struct guru yang field-nya disembunyikan.
- **Nilai:** skor tidak pernah dikirim ke siswa sebelum room `closed`.
- **Waktu:** timer, `started_at`, `deadline_at`, `submitted_at` selalu dari jam server (UTC di DB). Klien hanya menampilkan.
- **Submit:** semua jalur submit (manual, waktu habis, pelanggaran yang mencapai batas room, tutup room) lewat satu fungsi `finalize_attempt` yang idempoten dengan `SELECT … FOR UPDATE`.
- **Pelanggaran fokus (ADR-19, S15):** batasnya per room (`rooms.max_focus_violations`, 2–10, bawaan 2), jangan di-hard-code; saat room Aktif hanya boleh dinaikkan. Amnesti hanya oleh guru pemilik room, tidak menambah waktu, tidak menghapus riwayat pelanggaran, dan hanya membuka kembali attempt yang tertutup karena `focus_violation`. Mode pengawas tetap hanya-baca.
- **Asisten AI (ADR-20, ADR-22, ADR-23; S16, S18, S19):** AI hanya merekomendasikan; draf tampil di layar tinjauan dan baru menjadi soal setelah guru menerima dan menyimpan, AI tidak pernah menyimpan ke room atau mengaktifkan room. Prompt hanya dari satu template berversi di kode (`prompt_version`, `docs/TRD.md` 6.14), sama untuk semua provider, model, jenjang, dan mapel: jangan menulis prompt per provider atau per jenjang, jangan membuat template bisa diubah dari UI, dan ubah template hanya dengan menaikkan versinya. Output AI selalu divalidasi server terhadap skema JSON berversi di kode (`soal-pg-v3`, kunci sebagai `answer_index`; permintaan tanpa gambar sama persis dengan `soal-pg-v2`); jangan menerima output yang tidak cocok skema, dan jangan mengandalkan model untuk patuh. Versi template baru wajib lulus eval kualitas (`docs/TRD.md` 6.14) sebelum rilis; eval memanggil API berbayar, jadi hanya dijalankan manual, tidak pernah di CI. Teks dari AI selalu dirender sebagai teks biasa, dan body galat provider tidak pernah diteruskan ke klien atau ditulis mentah ke log (log hanya memuat `error.type` dan `error.message` yang dipotong dan disamarkan, `docs/TRD.md` 7). Hanya backend yang memanggil provider; API key terenkripsi dengan `AI_SECRET_KEY` dan tidak pernah ada di respons, log, audit log, maupun pesan error; yang dikirim ke provider hanya parameter soal (tanpa data siswa, guru, sekolah, nilai, atau jawaban). Endpoint Custom wajib `https://` dan tidak boleh mengarah ke alamat lokal/privat. Draf AI selalu lewat pemeriksaan server dan tinjauan guru sebelum menjadi soal; jatah harian hanya berkurang saat draf berhasil dibuat. CI dan seed memakai provider tiruan, tidak pernah API berbayar.
- **Rumus (ADR-21, usulan S17, ditunda):** selama S17 belum dikerjakan, LMS tidak menafsirkan LaTeX dan AI diminta menulis rumus sebagai teks biasa (Unicode). Saat S17 dikerjakan: rumus hanya dibaca dari teks ber-`body_format = tex`; soal lama `plain` tidak pernah diubah atau ditafsirkan ulang. Renderer dimuat hanya untuk room berisi rumus; jangan menambah ukuran halaman ujian tanpa diukur `pnpm size:exam`.
- **Gambar draf AI (ADR-26, S20):** mati secara bawaan dan berlapis dua: super admin menyalakan `ai_config.figures_enabled`, lalu guru mencentang "Sertakan gambar bila perlu" per permintaan; jangan menyalakannya sebagai bawaan. Paling banyak satu gambar per soal, hanya di teks soal, tidak pernah di pilihan jawaban. SVG dari AI adalah masukan tidak tepercaya: tidak pernah dikirim ke browser dan tidak pernah disimpan, selalu diperiksa dengan daftar izin di `domain` (jangan diubah menjadi daftar larangan), dirasterkan server tanpa memuat berkas, URL, atau font sistem, lalu masuk pipeline `docs/TRD.md` 6.9; draf hanya membawa `image_key`. Soal yang gambarnya tidak lolos dibuang, bukan disimpan tanpa gambar. Permintaan tanpa gambar harus tetap mengirim prompt dan skema yang sama persis dengan `soal-pg-v2` (ada tesnya). Gambar draf yang tidak dipakai dihapus `housekeeping` lewat tabel `ai_generation_images`; jangan menghapus gambar yang masih dirujuk soal.
- **Akses room tidak dibatasi kelas (ADR-06):** siswa aktif mana pun yang tahu Room ID/link boleh masuk. Kelas sasaran room (opsional, bisa lebih dari satu) hanya untuk progres, rekap, dan status Tidak mengerjakan; jangan pernah dipakai sebagai syarat akses.
- **Room ID yang tidak valid** (tidak ada, belum aktif, ditutup) selalu dijawab `404 ROOM_UNAVAILABLE` yang identik.
- **Branding (ADR-10):** nama, logo, warna, dan teks sekolah tidak pernah di-hard-code; selalu dari `GET /public/branding`. Warna semantik dan netral tidak ikut diubah sekolah.
- **Setup awal (ADR-08):** wizard `/setup` hanya sekali, wajib `SETUP_TOKEN`; setelah selesai menolak dengan `SETUP_ALREADY_DONE`.
- **Akun:** hanya super admin yang membuat/mengubah akun, dan **password diisi oleh super admin** (ADR-12), bukan dibangkitkan acak. Satu-satunya validasi: minimal 8 karakter (`WEAK_PASSWORD`, pesan "Password minimal 8 karakter."); jangan menambah pengecekan username/NISN atau daftar password umum. Server tidak pernah mengembalikan password; klien menampilkannya sekali dari isian form (`AccountCreatedDialog`). Tidak ada lupa/ganti password mandiri.
- **Satu super admin (ADR-11):** dijaga unique index; tidak ada endpoint membuat super admin kedua; super admin tidak bisa menonaktifkan dirinya; pemulihan lewat CLI `admin reset-superadmin`.
- **Kelas/mapel (ADR-13):** yang sudah dipakai tidak boleh dihapus (`IN_USE`), hanya diarsipkan (`archived_at`).
- **Penyimpanan:** MVP hanya disk lokal server lewat trait `ImageStore`; jangan menambah S3/cloud storage. Logo sekolah opsional.
- **RAM 2 GB:** Argon2 maks 4 hashing bersamaan, pool DB maks 15, worker maks 1 job berat bersamaan. Jangan menambah layanan baru ke docker-compose tanpa persetujuan.
- **Frontend:** hanya token dari `tokens.css`; tidak ada hex/px acak di komponen. Teks UI Bahasa Indonesia, pakai microcopy di `docs/DESIGN_SYSTEM.md` bagian 6 persis.
- **Rahasia:** tidak ada password, key, atau `.env` di repo. Variabel baru masuk `.env.example`.
- **Gambar:** semua upload lewat pipeline kompresi `docs/TRD.md` 6.9 (WebP lossy, maks 1600 px + thumbnail 400 px, EXIF dibuang, file asli tidak disimpan). Jangan menulis kompresor sendiri dan jangan menyimpan file mentah.
- **Data contoh:** soal seed ditulis sendiri; jangan menyalin soal ujian resmi atau bank soal berhak cipta. Seed menolak jalan di `APP_ENV=production`.

## Konvensi kode

- Rust: tidak ada `unwrap()`/`expect()` di luar tes; error domain pakai `thiserror` dan dipetakan ke katalog kode error (`docs/TRD.md` 12.1). Waktu pakai `time::OffsetDateTime` UTC. ID pakai UUID v7.
- Migrasi: hanya menambah (kompatibel mundur); jangan mengedit migrasi yang sudah di-merge. Migrasi berjalan otomatis saat aplikasi start, dan harus aman untuk `upgrade.sh` dari versi sebelumnya.
- Frontend: data server lewat TanStack Query; tipe dari OpenAPI, bukan ditulis tangan. Setiap komponen UI baru punya story Storybook untuk semua state-nya.
- Identifier dan komentar kode dalam bahasa Inggris; dokumen dan teks UI dalam Bahasa Indonesia.
- Commit: Conventional Commits (`feat(exam): autosave per jawaban`), sebut nomor slice di badan commit.
