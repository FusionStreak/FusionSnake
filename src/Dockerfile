# Builds the dashboard SPA; the Rust stage embeds the result via DASHBOARD_DIST.
# Keep the node major in sync with `node-version` in .github/workflows/ci.yml.
FROM node:22-slim AS dashboard

WORKDIR /dashboard
RUN corepack enable
# Manifest first so the install layer is cached across source changes.
COPY dashboard/package.json dashboard/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY dashboard/ ./
RUN pnpm build

# Keep in sync with rust-toolchain.toml.
FROM rust:1.100.1-slim AS builder

COPY . /usr/app
WORKDIR /usr/app

COPY --from=dashboard /dashboard/dist /dashboard-dist
ENV DASHBOARD_DIST=/dashboard-dist

RUN cargo install --path .

EXPOSE 6666

CMD [ "fusion-snake" ]
