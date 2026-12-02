# Image boemi-api: build multi-stage di CI (docs/TRD.md 9), hasil satu binary di debian-slim.
# Build dari root repo: docker build -f infra/docker/api.Dockerfile .
FROM rust:1.91-slim-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config \
    && apt-get clean
WORKDIR /src
COPY backend/ ./backend/
WORKDIR /src/backend
ENV SQLX_OFFLINE=true
# boemi-admin: CLI pemulihan super admin (ADR-11); seed: data contoh untuk
# staging & uji upgrade CI (menolak jalan di APP_ENV=production).
RUN cargo build --release --bin boemi-api --bin boemi-admin --bin seed

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && apt-get clean \
    && useradd --system --uid 10001 --create-home boemi \
    && mkdir -p /var/lib/boemi/images && chown -R boemi /var/lib/boemi
COPY --from=builder /src/backend/target/release/boemi-api /usr/local/bin/boemi-api
COPY --from=builder /src/backend/target/release/boemi-admin /usr/local/bin/boemi-admin
COPY --from=builder /src/backend/target/release/seed /usr/local/bin/boemi-seed
USER boemi
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=20s \
  CMD curl -fsS http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/boemi-api"]
