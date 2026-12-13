# tofes

A full-stack web app written in Rust with [Leptos](https://leptos.dev/), backed by
PostgreSQL and S3-compatible file storage.

It is used by the Gerência da Atenção Básica (Chapecó) to collect the health units' answers
to the Vigilância Sanitária (VISA) inspection reports, with sectors answering in sequence.
How it works: [docs/respostas-visa.md](docs/respostas-visa.md).

| Piece          | Technology                                                    |
| -------------- | ------------------------------------------------------------- |
| UI + server    | Leptos 0.8 (server-side rendering + hydration) on Axum 0.8    |
| Database       | PostgreSQL 18, accessed with [sqlx](https://github.com/launchbadge/sqlx) 0.8 |
| File storage   | Any S3-compatible service via `aws-sdk-s3` (SeaweedFS locally) |
| Packaging      | Multi-stage `Dockerfile` for deployment                       |

More detail: [docs/architecture.md](docs/architecture.md) ·
[docs/local-environment.md](docs/local-environment.md) ·
[docs/database.md](docs/database.md) · [docs/storage.md](docs/storage.md)

## Prerequisites (Windows)

```powershell
winget install Rustlang.Rustup
rustup target add wasm32-unknown-unknown
cargo binstall cargo-leptos     # or: cargo install cargo-leptos --locked
winget install PostgreSQL.PostgreSQL.18
```

You also need the MSVC C++ build tools (Visual Studio Build Tools). Docker is **not**
needed for local development.

## Local environment

One-time setup (creates the database, downloads SeaweedFS, registers the background
tasks, builds and starts the app):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\setup-local.ps1
```

After that, without you doing anything, even after a reboot:

| Service                 | Address                                   | Runs as                        |
| ----------------------- | ----------------------------------------- | ------------------------------ |
| **tofes (always-on)**   | <http://localhost:8080> (`/healthz`)      | scheduled task `tofes-app`     |
| PostgreSQL 18           | `localhost:5432`, user/password/db `tofes` | Windows service                |
| S3 storage (SeaweedFS)  | <http://localhost:8333>, key `tofes` / `tofes-dev-secret`, bucket `tofes` | scheduled task `tofes-storage` |

### Day-to-day development (hot reload)

```powershell
cargo leptos watch
```

Open <http://127.0.0.1:3000>. The page reloads when you save. It uses the same
database and bucket as the always-on version.

### Updating the always-on version

```powershell
powershell -ExecutionPolicy Bypass -File scripts\deploy-local.ps1
```

This builds a release, swaps it in, restarts it and waits until `/healthz` is OK.

See [docs/local-environment.md](docs/local-environment.md) for status, logs,
stopping, and resetting data.

## Useful commands

| Task                         | Command                                                    |
| ---------------------------- | ---------------------------------------------------------- |
| Status of everything         | `powershell -ExecutionPolicy Bypass -File scripts\status.ps1` |
| App logs                     | `Get-Content .local\logs\app.log -Wait -Tail 50`           |
| Postgres shell               | `& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' -h localhost -U tofes` (password `tofes`) |
| Release build                | `cargo leptos build --release`                             |
| Build the production image   | `docker build -t tofes .`                                  |
| Deploy to Kubernetes         | `kubectl apply -k deploy/k8s` — see [docs/kubernetes.md](docs/kubernetes.md) |

## Project layout

```
src/
  app.rs        Leptos components and server functions (shared by server and browser)
  lib.rs        Library root; `hydrate()` is the browser entry point
  main.rs       Server entry point: Axum router, /healthz, startup
  config.rs     Environment-variable configuration
  db.rs         Postgres pool + migrations
  storage.rs    S3 client wrapper (put/get/delete)
  state.rs      Shared server state (AppState)
migrations/     SQL migrations, applied automatically at startup
style/main.css  Global stylesheet (bundled as /pkg/tofes.css)
public/         Static files served as-is
config/         Configuration for local services (SeaweedFS credentials)
scripts/        Local environment scripts (setup, deploy, status)
.local/         (git-ignored) local binaries, storage data, logs, the always-on build
Dockerfile      Production image
docker-compose.yml  Optional full stack in containers
deploy/k8s/     Kubernetes manifests (app + Postgres + RustFS)
.github/        CI: builds and publishes the image to ghcr.io
```

## Configuration

The app reads these environment variables. Locally they come from `.env`
(created from [.env.example](.env.example)).

| Variable               | Purpose                                                        |
| ---------------------- | -------------------------------------------------------------- |
| `DATABASE_URL`         | Postgres connection string                                     |
| `S3_ENDPOINT`          | S3 endpoint URL; leave empty for AWS S3                        |
| `S3_REGION`            | Region name (`us-east-1` works for most self-hosted stores)   |
| `S3_BUCKET`            | Bucket for uploaded files (created at startup if missing)      |
| `S3_ACCESS_KEY_ID`     | Access key                                                     |
| `S3_SECRET_ACCESS_KEY` | Secret key                                                     |
| `S3_FORCE_PATH_STYLE`  | `true` for most self-hosted stores, `false` for AWS            |
| `LEPTOS_SITE_ADDR`     | Address to listen on (`127.0.0.1:3000` for watch, `:8080` always-on, `0.0.0.0:8080` in Docker) |
| `PUBLIC_URL`           | Address people use to reach the app, used to build the access links (default `http://<LEPTOS_SITE_ADDR>`) |
| `ADMIN_USER`           | Login for the GAB panel (HTTP Basic)                           |
| `ADMIN_PASSWORD`       | Password for the GAB panel. Without both, the panel is blocked |
| `RUST_LOG`             | Log filter, e.g. `info,tofes=debug`                            |
