# Sets a new password for the local "postgres" superuser when it is unknown.
# Needs administrator rights (it briefly edits pg_hba.conf and restarts the service):
#
#   Start-Process powershell -Verb RunAs -ArgumentList '-ExecutionPolicy Bypass -File scripts\reset-postgres-password.ps1'
#
# The new password is saved to .local\postgres-superuser-password.txt (git-ignored).

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\common.ps1"

$dataDir = 'C:\Program Files\PostgreSQL\18\data'
$hba = Join-Path $dataDir 'pg_hba.conf'
$backup = "$hba.tofes-backup"
$psql = Join-Path $PgBin 'psql.exe'
$log = Join-Path $LogDir 'reset-postgres-password.log'

Start-Transcript -Path $log -Force | Out-Null
try {
    Copy-Item $hba $backup -Force
    # Temporarily trust local connections only.
    Set-Content -Encoding ascii $hba "host all all 127.0.0.1/32 trust`r`nhost all all ::1/128 trust"
    Restart-Service $PgService

    $pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ })
    & $psql -h 127.0.0.1 -U postgres -d postgres -c "alter user postgres with password '$pw'" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'could not set the password' }
    Set-Content -Path (Join-Path $LocalDir 'postgres-superuser-password.txt') -Value $pw -Encoding ascii -NoNewline
    Write-Host 'New postgres password saved to .local\postgres-superuser-password.txt' -ForegroundColor Green
} finally {
    if (Test-Path $backup) { Move-Item $backup $hba -Force }
    Restart-Service $PgService
    Stop-Transcript | Out-Null
}
