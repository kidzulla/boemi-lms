<h1 align="center">Boemi LMS</h1>

<p align="center">
  Aplikasi kuis dan ujian pilihan ganda untuk sekolah.<br>
  Sumber terbuka, dipasang di server sekolah sendiri, dan tampil dengan nama, logo, serta warna sekolah.
</p>

<p align="center">
  <a href="https://github.com/kidzulla/boemi-lms/releases/latest"><img alt="Rilis terbaru" src="https://img.shields.io/github/v/release/kidzulla/boemi-lms?label=rilis"></a>
  <a href="LICENSE"><img alt="Lisensi AGPL-3.0" src="https://img.shields.io/badge/lisensi-AGPL--3.0-blue"></a>
  <a href="https://github.com/kidzulla/boemi-lms/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kidzulla/boemi-lms/actions/workflows/ci.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="#instalasi">Instalasi</a> ·
  <a href="#fitur">Fitur</a> ·
  <a href="#tangkapan-layar">Tangkapan layar</a> ·
  <a href="infra/docs/INSTALL.md">Panduan lengkap</a> ·
  <a href="#pengembangan">Pengembangan</a>
</p>

![Guru memantau room ujian yang sedang berjalan](docs/screenshots/guru-progres.png)

Guru membuat room dan soal, siswa masuk lewat Room ID atau link lalu mengerjakan dari HP atau laptop dengan timer dari server, dan nilai dihitung otomatis. Satu instalasi dipakai satu sekolah; datanya tetap di server sekolah itu.

## Fitur

**Untuk guru**

- Room ujian dengan soal pilihan ganda (2–5 opsi), gambar di soal dan opsi, pengacakan soal dan opsi.
- Pantauan langsung: siapa yang sedang mengerjakan, sudah mengirim, atau belum mulai.
- Nilai otomatis, rekap per room, dan unduhan rekap Excel.
- Mode fokus: pindah tab atau aplikasi dicatat; setelah batas yang guru tentukan, jawaban terkirim otomatis. Guru bisa memberi amnesti.
- Asisten AI pembuat draf soal (opsional, memakai API key milik sekolah). Draf selalu ditinjau guru sebelum menjadi soal.

**Untuk siswa**

- Masuk dengan Room ID atau link, tanpa memasang aplikasi.
- Jawaban tersimpan otomatis setiap kali dipilih; waktu dihitung server, jadi aman bila koneksi terputus sebentar.
- Tampilan ringan untuk HP kelas bawah.

**Untuk sekolah**

- Super admin mengelola kelas, mata pelajaran, akun guru, siswa, dan pengawas.
- Nama, logo, warna, dan teks sambutan sekolah diatur dari menu Profil sekolah.
- Akun pengawas dengan dashboard pantauan hanya-baca.
- Backup harian otomatis, skrip restore dan upgrade, serta pemberitahuan versi baru di menu Sistem.

## Tangkapan layar

Semua gambar diambil dari data contoh (`make seed PROFILE=demo`), bukan data sekolah sungguhan.

| Halaman login dengan identitas sekolah | Dashboard super admin |
| --- | --- |
| ![Halaman login](docs/screenshots/login.png) | ![Dashboard super admin](docs/screenshots/admin-dashboard.png) |

| Guru menyusun soal | Nilai setelah room ditutup |
| --- | --- |
| ![Editor soal](docs/screenshots/guru-soal.png) | ![Rekap nilai](docs/screenshots/guru-nilai.png) |

<p align="center">
  <img alt="Siswa melihat aturan ujian sebelum mulai" src="docs/screenshots/siswa-mulai.png" width="280">
  &nbsp;&nbsp;
  <img alt="Siswa mengerjakan soal di HP" src="docs/screenshots/siswa-kerjakan.png" width="280">
</p>
<p align="center"><em>Tampilan siswa di HP: aturan ujian sebelum mulai, lalu halaman mengerjakan.</em></p>

## Instalasi

Ringkasan di bawah cukup untuk pemasangan baku. Penjelasan tiap langkah, backup, upgrade, dan pemecahan masalah ada di [`infra/docs/INSTALL.md`](infra/docs/INSTALL.md).

### Yang perlu disiapkan

| | Minimum |
| --- | --- |
| Server | VPS atau server sekolah, 2 vCPU, 2 GB RAM, disk 40 GB, dengan Ubuntu 22.04/24.04 LTS atau Debian 12 (amd64 atau arm64) |
| Domain | Satu domain atau subdomain yang diarahkan ke IP server (mis. `ujian.sekolah.sch.id`) |
| Port | 80 dan 443 terbuka ke internet (untuk HTTPS otomatis) |
| Akses | Login SSH dengan hak `sudo` |

Tidak perlu compile apa pun: image aplikasi sudah jadi dan ditarik otomatis.

### 1. Pasang Docker

```bash
curl -fsSL https://get.docker.com | sudo sh
```

Disarankan juga menambah swap 2 GB dan menyetel zona waktu server; lihat [INSTALL.md bagian 3](infra/docs/INSTALL.md#3-menyiapkan-server-sekali-saja).

### 2. Unduh paket rilis

```bash
VERSI=$(curl -fsSL https://github.com/kidzulla/boemi-lms/releases/latest/download/latest.json | sed -E 's/.*"latest_version":"([^"]+)".*/\1/')
curl -fsSLO "https://github.com/kidzulla/boemi-lms/releases/download/v$VERSI/boemi-v$VERSI.zip"
sudo apt-get install -y unzip
sudo unzip "boemi-v$VERSI.zip" -d /opt && sudo mv "/opt/boemi-v$VERSI" /opt/boemi
```

Paket juga bisa diunduh manual dari halaman [Releases](https://github.com/kidzulla/boemi-lms/releases/latest).

### 3. Jalankan pemasang

```bash
cd /opt/boemi && sudo ./install.sh
```

Pemasang menanyakan domain, email (untuk sertifikat HTTPS), dan zona waktu sekolah. Setelah itu ia membuat file `.env` berisi rahasia acak, menyalakan tiga layanan (`web`, `app`, `db`), memasang backup harian, lalu mencetak alamat wizard setup beserta **token setup**.

### 4. Selesaikan wizard setup

Buka `https://domain-anda/setup`, isi token setup, nama sekolah, dan akun super admin. Wizard hanya bisa dijalankan sekali. Setelah itu masuk sebagai super admin, lalu isi kelas, mata pelajaran, akun guru dan siswa, serta tampilan sekolah.

> Simpan salinan `/opt/boemi/.env` di tempat aman. File itu berisi rahasia instalasi; tanpa file itu data tidak bisa dibuka.

### Setelah terpasang

| Keperluan | Perintah (dari `/opt/boemi`) | Panduan |
| --- | --- | --- |
| Backup manual | `sudo ./backup.sh` | [Bagian 7](infra/docs/INSTALL.md#7-backup) |
| Memulihkan dari backup | `sudo ./restore.sh <folder-backup>` | [Bagian 8](infra/docs/INSTALL.md#8-memulihkan-restore) |
| Memperbarui ke versi baru | ekstrak paket baru ke `/opt/boemi`, lalu `sudo ./upgrade.sh` | [Bagian 9](infra/docs/INSTALL.md#9-memperbarui-ke-versi-baru-upgrade) |
| Lupa password super admin | lihat panduan | [Bagian 10](infra/docs/INSTALL.md#10-lupa-password-super-admin) |

Masih memakai versi lama bernama Quiziz (1.3.x atau lebih lama)? Instalasi itu tidak bisa diperbarui dengan `upgrade.sh`; ikuti [INSTALL.md bagian 9.1](infra/docs/INSTALL.md#91-pindah-dari-quiziz-versi-13x-atau-lebih-lama).

## Pengembangan

```bash
cp .env.example .env && make dev        # docker compose: web (Caddy), app (Rust), db (Postgres)
make seed PROFILE=demo                  # data contoh; password semua akun contoh tercetak di akhir
```

Tanpa Docker: jalankan PostgreSQL 16 sendiri, isi `DATABASE_URL` di `.env`, lalu `make dev-local` (API di `:8080`, Vite di `:5173` dengan proxy `/api` dan `/health`).

Perintah lain: `make test`, `make lint`, `make openapi`, `make sqlx-prepare`, `make release-image`. Daftar lengkap: `make help`.

**Prasyarat**

- Rust sesuai `rust-toolchain.toml` (rustup memasangnya otomatis), plus `cargo-nextest`, `sqlx-cli` 0.8, `cargo-audit`, `cargo-deny`.
- Node 24 LTS (`.nvmrc`) dan pnpm (versi di `frontend/package.json` → `packageManager`).
- PostgreSQL 16+ (lokal atau lewat Docker).

**Struktur repo**

```
backend/     Cargo workspace: api, domain, infra, worker, migrations, seed, tests/support
frontend/    React 19 + TypeScript + Vite, TanStack Router/Query, Tailwind v4, shadcn/ui
contracts/   openapi.yaml (dibangkitkan dari kode, di-commit)
infra/       Caddyfile, Dockerfile, skrip paket rilis, docs/INSTALL.md
docs/        TRD, PRD, design system, tangkapan layar
```

**Dokumen**

| Dokumen | Isi |
| --- | --- |
| [`docs/TRD.md`](docs/TRD.md) | Arsitektur, model data, API, keamanan, dan keputusan desain (ADR) |
| [`docs/PRD.md`](docs/PRD.md) | Kebutuhan produk dan alur pengguna |
| [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) | Token, komponen, dan teks antarmuka |
| [`CLAUDE.md`](CLAUDE.md) | Aturan kerja untuk Claude Code di repo ini |

## Berkontribusi

Repo ini menerima salinan satu arah per rilis dari repo pengembangan utama (ADR-24), jadi riwayat commit-nya satu commit per versi. Laporan bug dan usulan lewat [Issue](https://github.com/kidzulla/boemi-lms/issues); aturan lengkapnya di [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Lisensi

[GNU Affero General Public License v3.0](LICENSE). Anda bebas memakai, mengubah, dan menyebarkan Boemi LMS. Jika Anda mengubahnya lalu menjalankannya sebagai layanan untuk orang lain, perubahan itu wajib dibuka dengan lisensi yang sama.
