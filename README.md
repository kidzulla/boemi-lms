# Boemi LMS — Modul Kuis & Ujian

LMS ujian pilihan ganda **sumber terbuka, self-hosted, dan white-label**: satu instalasi = satu sekolah
(ADR-01). Guru membuat room dan soal, siswa mengerjakan lewat Room ID atau link dengan timer server, dan
nilai dihitung otomatis.

**Memasang untuk sekolah Anda?** Unduh `boemi-vX.Y.Z.zip` dari halaman Releases repo ini, lalu ikuti
[`infra/docs/INSTALL.md`](infra/docs/INSTALL.md). Server minimum: 2 vCPU, 2 GB RAM, 40 GB, dengan Docker.
Tidak perlu compile apa pun.

 Dokumen utama: [`docs/TRD.md`](docs/TRD.md), [`docs/PRD.md`](docs/PRD.md),
[`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md). Aturan kerja untuk Claude Code di [`CLAUDE.md`](CLAUDE.md).

## Menjalankan

```bash
cp .env.example .env && make dev        # docker compose: web (Caddy), app (Rust), db (Postgres)
```

Tanpa Docker (pengembangan lokal): jalankan Postgres 16 sendiri, isi `DATABASE_URL` di `.env`,
lalu `make dev-local` (API di :8080, Vite di :5173 dengan proxy `/api` dan `/health`).

Perintah lain: `make test`, `make lint`, `make openapi`, `make sqlx-prepare`, `make seed PROFILE=demo`,
`make release-image`. Lihat `make help`.

## Prasyarat pengembang

- Rust sesuai `rust-toolchain.toml` (rustup memasangnya otomatis) + `cargo-nextest`, `sqlx-cli` 0.8,
  `cargo-audit`, `cargo-deny`.
- Node 24 LTS (`.nvmrc`) + pnpm (versi di `frontend/package.json` → `packageManager`).
- PostgreSQL 16+ (lokal atau lewat Docker).

## Struktur

```
backend/     Cargo workspace: api, domain, infra, worker, migrations, seed, tests/support
frontend/    React 19 + TypeScript + Vite, TanStack Router/Query, Tailwind v4, shadcn/ui
contracts/   openapi.yaml (dibangkitkan dari kode, di-commit)
infra/       Caddyfile, Dockerfile, skrip paket rilis
docs/        TRD, PRD, design system
```

## Berkontribusi

Repo publik menerima salinan satu arah per rilis dari repo pengembangan utama (ADR-24). Laporan bug dan
usulan lewat Issue; aturan lengkapnya di [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Lisensi

[GNU Affero General Public License v3.0](LICENSE). Anda bebas memakai, mengubah, dan menyebarkan Boemi LMS.
Jika Anda mengubahnya lalu menjalankannya sebagai layanan untuk orang lain, perubahan itu wajib dibuka
dengan lisensi yang sama.
