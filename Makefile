# Boemi LMS — perintah standar (docs/TRD.md 16.3). Jalankan dari root repo.
SHELL := /bin/bash
.DEFAULT_GOAL := help

PROFILE ?= demo
COMPOSE ?= docker compose
CARGO   ?= cargo
PNPM    ?= pnpm
ORG     ?= ORG
VERSION ?= $(shell git describe --tags --always --dirty 2>/dev/null || echo dev)

.PHONY: help dev dev-local test test-backend test-frontend test-infra lint lint-backend \
        lint-frontend lint-infra openapi seed release-image release-package sqlx-prepare fmt

help: ## Daftar perintah
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-16s\033[0m %s\n", $$1, $$2}'

dev: ## Jalankan semua layanan via docker compose (web, app, db)
	@test -f .env || { echo "Salin dulu: cp .env.example .env"; exit 1; }
	$(COMPOSE) up --build

dev-local: ## Tanpa Docker: API via cargo run + Vite dev server (butuh Postgres lokal di DATABASE_URL)
	@test -f .env || { echo "Salin dulu: cp .env.example .env"; exit 1; }
	( set -a && source .env && set +a && cd backend && $(CARGO) run --bin boemi-api ) & \
	( cd frontend && $(PNPM) dev ); wait

test: test-backend test-frontend test-infra ## Semua tes (cargo nextest + vitest + skrip rilis)

test-backend: ## cargo nextest (tes integrasi butuh DATABASE_URL ke Postgres yang hidup)
	cd backend && $(CARGO) nextest run --workspace

test-frontend: ## vitest
	cd frontend && $(PNPM) test

test-infra: ## Tes skrip paket rilis (install/upgrade/backup/restore) dengan stub docker
	bash infra/scripts/tests/run.sh

lint: lint-backend lint-frontend lint-infra ## fmt, clippy -D warnings, tsc, eslint, shellcheck

lint-backend: ## cargo fmt --check + clippy -D warnings
	cd backend && $(CARGO) fmt --all -- --check
	cd backend && $(CARGO) clippy --workspace --all-targets -- -D warnings

lint-frontend: ## tsc + eslint
	cd frontend && $(PNPM) typecheck
	cd frontend && $(PNPM) lint

INFRA_SCRIPTS := infra/scripts/*.sh infra/scripts/tests/*.sh
lint-infra: ## shellcheck skrip rilis (dilewati dengan peringatan bila shellcheck tidak terpasang)
	@if command -v shellcheck >/dev/null 2>&1; then shellcheck -x $(INFRA_SCRIPTS) && echo "shellcheck OK"; \
	else echo "PERINGATAN: shellcheck tidak terpasang, lint skrip dilewati (CI tetap menjalankannya)"; fi

fmt: ## Rapikan format Rust + frontend
	cd backend && $(CARGO) fmt --all
	cd frontend && $(PNPM) format

openapi: ## Generate contracts/openapi.yaml dari kode (utoipa) + tipe TypeScript frontend
	cd backend && $(CARGO) run --quiet --bin export-openapi > ../contracts/openapi.yaml
	cd frontend && $(PNPM) openapi

sqlx-prepare: ## Perbarui cache query offline backend/.sqlx (butuh DATABASE_URL)
	cd backend && $(CARGO) sqlx prepare --workspace -- --all-targets

seed: ## Muat data contoh: make seed PROFILE=demo|test|load (menolak di APP_ENV=production)
	@test -f .env || { echo "Salin dulu: cp .env.example .env"; exit 1; }
	set -a && source .env && set +a && cd backend && $(CARGO) run --quiet --bin seed -- --profile $(PROFILE) --reset

release-package: ## Paket rilis dist/boemi-vX.Y.Z.zip: make release-package VERSION=v1.0.0 ORG=nama-org
	infra/scripts/build-release.sh $(VERSION) --org $(ORG) --out dist

release-image: ## Build image boemi-api & boemi-web lokal (mesin RAM >= 8 GB)
	docker build -f infra/docker/api.Dockerfile -t ghcr.io/$(ORG)/boemi-api:$(VERSION) .
	docker build -f infra/docker/web.Dockerfile -t ghcr.io/$(ORG)/boemi-web:$(VERSION) .
