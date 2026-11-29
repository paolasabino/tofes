# Local environment (Windows, no Docker)

Everything runs natively, so no WSL or Docker is needed.

| Piece                 | What it is                                   | Started by                         |
| --------------------- | -------------------------------------------- | ---------------------------------- |
| PostgreSQL 18         | EDB Windows installer, service `postgresql-x64-18` | Windows, automatically at boot |
| SeaweedFS (S3)        | `.local\seaweedfs\weed.exe`                  | scheduled task `tofes-storage`, at sign-in |
| tofes (always-on)     | release build copied to `.local\app`         | scheduled task `tofes-app`, at sign-in |
| tofes (hot reload)    | `cargo leptos watch`                         | you, when developing               |

Both scheduled tasks run as your user, hidden, and are restarted by Windows if they
crash. You can see them in *Task Scheduler* under the names above.

## Scripts

All in `scripts/`. Run them with
`powershell -ExecutionPolicy Bypass -File scripts\<name>.ps1`.

| Script                        | What it does                                                    |
| ----------------------------- | --------------------------------------------------------------- |
| `setup-local.ps1`             | One-time (re-runnable) setup: `.env`, SeaweedFS download, tasks, database role/db, first deploy |
| `deploy-local.ps1`            | Release build → `.local\app`, restart `tofes-app`, wait for `/healthz` |
| `status.ps1`                  | State of the Postgres service, both tasks, ports and `/healthz` |
| `reset-postgres-password.ps1` | (Administrator) sets a new `postgres` superuser password and saves it to `.local\postgres-superuser-password.txt` |
| `run-app.ps1`, `run-storage.ps1` | What the scheduled tasks execute; not meant to be run by hand |

## Ports

| Port   | Used by                                                 |
| ------ | ------------------------------------------------------- |
| 3000   | `cargo leptos watch` (3001 is its live-reload socket)  |
| 8080   | always-on tofes                                         |
| 5432   | PostgreSQL                                              |
| 8333   | SeaweedFS S3 API                                        |
| 9333, 8888, 18080 (+10000 for gRPC) | SeaweedFS internal (master, filer, volume) |

Everything listens on `127.0.0.1` only, except Postgres, which listens on all
interfaces but only accepts password logins.

## Logs and data

All under `.local\` (git-ignored):

- `logs\app.log`, `logs\storage.log`
- `storage-data\`: stored files
- `app\`: the always-on build

Postgres data lives in `C:\Program Files\PostgreSQL\18\data`.

## Common tasks

Stop / start the background pieces:

```powershell
Stop-ScheduledTask tofes-app; Stop-ScheduledTask tofes-storage
Start-ScheduledTask tofes-storage; Start-ScheduledTask tofes-app
```

Reset local data:

```powershell
Stop-ScheduledTask tofes-app; Stop-ScheduledTask tofes-storage
Remove-Item -Recurse -Force .local\storage-data
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' -h localhost -U postgres -c "drop database tofes" -c "create database tofes owner tofes"
Start-ScheduledTask tofes-storage; Start-ScheduledTask tofes-app
```

Remove the background tasks entirely:

```powershell
Unregister-ScheduledTask tofes-app -Confirm:$false
Unregister-ScheduledTask tofes-storage -Confirm:$false
```

## Why not Docker locally

Docker Desktop on Windows needs WSL 2, which was unreliable on this machine. The app
itself is the same either way: it only needs a Postgres URL and S3 settings. The
`Dockerfile` builds the production image, and `docker-compose.yml` runs the whole stack
in containers wherever Docker works.
