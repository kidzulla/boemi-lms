# Image boemi-web: build SPA dengan Vite lalu sajikan lewat Caddy.
# Build dari root repo: docker build -f infra/docker/web.Dockerfile .
FROM node:24-bookworm-slim AS builder
RUN corepack enable
WORKDIR /src/frontend
COPY frontend/package.json frontend/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend/ ./
COPY contracts/ ../contracts/
RUN pnpm build

FROM caddy:2-alpine
COPY infra/Caddyfile /etc/caddy/Caddyfile
COPY --from=builder /src/frontend/dist /srv
EXPOSE 80 443
