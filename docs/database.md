# Database (PostgreSQL)

## Access

The app uses [sqlx](https://github.com/launchbadge/sqlx) 0.8 with a connection pool
(`PgPool`, created in `src/db.rs`). Server functions get it from the shared state:

```rust
let state = expect_context::<crate::state::AppState>();
let rows = sqlx::query_as::<_, MyRow>("select ... where id = $1")
    .bind(id)
    .fetch_all(&state.db)
    .await?;
```

Queries use the runtime-checked API (`sqlx::query`, `query_as`, `query_scalar`). That
keeps builds independent of a running database. The compile-time macros
(`sqlx::query!`) would need a live database or prepared offline data (`cargo sqlx
prepare`) for every build, including the Docker build.

## Migrations

- Files live in `migrations/`, named `<timestamp>_<description>.sql`.
- They are embedded in the binary (`sqlx::migrate!`) and applied automatically at
  startup, in order. Applied migrations are recorded in `_sqlx_migrations`.
- Never edit a migration that has been applied anywhere; add a new one instead.

Create a new one with a timestamp later than the existing ones, for example
`migrations/20261201120000_add_users.sql`. Optionally install the CLI for helpers:

```powershell
cargo install sqlx-cli --no-default-features --features rustls,postgres
sqlx migrate add add_users
```

## Current schema

| Table          | Purpose                                                |
| -------------- | ------------------------------------------------------ |
| `stored_files` | Metadata of files kept in S3 storage (see storage.md)  |

## Local database

PostgreSQL 18 installed natively (Windows service `postgresql-x64-18`, starts at boot).
`scripts\setup-local.ps1` creates the `tofes` role and database.

- connection string: `postgres://tofes:tofes@localhost:5432/tofes`
- shell: `& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' -h localhost -U tofes`
- superuser `postgres`: password in `.local\postgres-superuser-password.txt`; if it is
  lost, run `scripts\reset-postgres-password.ps1` as administrator
- reset: see [local-environment.md](local-environment.md#common-tasks)
