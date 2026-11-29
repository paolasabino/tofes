# Architecture

## Overview

tofes is a single Rust crate compiled twice by `cargo-leptos`:

- **Server** (`--features ssr`): an Axum web server that renders pages to HTML,
  runs server functions, talks to PostgreSQL and the S3 storage, and serves the
  static bundle.
- **Client** (`--features hydrate`, target `wasm32-unknown-unknown`): the same
  Leptos components compiled to WebAssembly. It "hydrates" the server-rendered
  HTML so the page becomes interactive.

```
Browser ──HTTP──▶ Axum (tofes server) ──▶ PostgreSQL   (structured data)
   ▲                    │
   └── /pkg/*.wasm,js,css └──────────────▶ S3 storage   (file bytes)
```

Code that must only exist on the server (database, storage, secrets) lives in modules
gated with `#[cfg(feature = "ssr")]` (`config`, `db`, `state`, `storage`). Components
in `app.rs` are shared.

## Request flow

1. The browser requests a page. Axum matches it against the Leptos routes and renders
   HTML, including data loaded through server functions.
2. The browser downloads `/pkg/tofes.js` + `/pkg/tofes_bg.wasm` and hydrates.
3. Further data loads and actions call **server functions** (`#[server]` in `app.rs`),
   which run on the server as HTTP endpoints under `/api/...`.

## Server state

`AppState` (`src/state.rs`) holds the Leptos options, the Postgres pool (`PgPool`) and
the `Storage` client. It is:

- the Axum router state, available to plain handlers (e.g. `/healthz`) via `State<AppState>`;
- provided as Leptos context, so server functions get it with
  `expect_context::<AppState>()`.

## Startup

`main.rs`:

1. loads `.env` (native dev only) and initialises logging (`RUST_LOG`);
2. reads configuration from the environment (`config.rs`);
3. connects to Postgres, retrying while it starts, and runs pending migrations;
4. creates the storage bucket if it does not exist;
5. serves on `LEPTOS_SITE_ADDR`.

## Health check

`GET /healthz` returns `200` when both Postgres and the storage bucket respond, `503`
otherwise. The Docker image uses it as its `HEALTHCHECK`.

## Environments

| Environment         | How it runs                                   | URL                     |
| ------------------- | --------------------------------------------- | ----------------------- |
| Local (always on)   | release build run by a scheduled task ([local-environment.md](local-environment.md)) | http://localhost:8080   |
| Local (hot reload)  | `cargo leptos watch`                          | http://127.0.0.1:3000   |
| Containers (optional) | `docker compose up -d --build`              | http://localhost:8080   |
| Production          | The Docker image, with real env values        | —                       |

## Container image

The `Dockerfile` is multi-stage:

1. **builder** (`rust:1-bookworm`): installs `cargo-leptos` and the wasm target, then
   runs `cargo leptos build --release`. Cargo registry and `target/` are cache mounts,
   so rebuilds are incremental.
2. **runtime** (`debian:bookworm-slim`): only the server binary, the `site/` bundle and
   `Cargo.toml` (read by Leptos for its settings). Runs as a non-root user on port 8080.

TLS uses rustls, so the image needs no OpenSSL.
