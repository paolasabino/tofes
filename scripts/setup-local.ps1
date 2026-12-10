# One-time setup of the native local environment (no Docker needed). Safe to re-run.
#
#   powershell -ExecutionPolicy Bypass -File scripts\setup-local.ps1
#
# Prerequisite: PostgreSQL 18 installed (winget install PostgreSQL.PostgreSQL.18).
# It will:
#   1. create .env from .env.example if missing
#   2. download SeaweedFS (S3-compatible storage) into .local\seaweedfs
#   3. register two scheduled tasks that start at sign-in: tofes-storage and tofes-app
#   4. create the `tofes` database role and database
#   5. build and start the always-on app at http://localhost:8080

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\common.ps1"

# 1. .env
$envFile = Join-Path $Root '.env'
if (-not (Test-Path $envFile)) {
    Copy-Item (Join-Path $Root '.env.example') $envFile
    Write-Host '==> Created .env from .env.example'
}

# 2. SeaweedFS
if (-not (Test-Path $SeaweedExe)) {
    Write-Host "==> Downloading SeaweedFS $SeaweedVersion"
    New-Item -ItemType Directory -Force $SeaweedDir | Out-Null
    $base = "https://github.com/seaweedfs/seaweedfs/releases/download/$SeaweedVersion"
    $zip = Join-Path $env:TEMP "seaweedfs-$SeaweedVersion.zip"
    Invoke-WebRequest -UseBasicParsing "$base/windows_amd64.zip" -OutFile $zip
    $md5 = (Invoke-WebRequest -UseBasicParsing "$base/windows_amd64.zip.md5").Content
    if ($md5 -is [byte[]]) { $md5 = [Text.Encoding]::ASCII.GetString($md5) }
    $expected = ($md5.Trim() -split '\s+')[0]
    $actual = (Get-FileHash $zip -Algorithm MD5).Hash
    if ($actual -ne $expected) { throw "SeaweedFS checksum mismatch ($actual vs $expected)" }
    Expand-Archive -Force $zip $SeaweedDir
    Remove-Item $zip
}

# 3. Scheduled tasks (run as you, at sign-in, restarted if they crash)
$user = "$env:USERDOMAIN\$env:USERNAME"
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) `
    -MultipleInstances IgnoreNew
# At sign-in, and every 5 minutes after that: if the task is already running nothing
# happens (IgnoreNew); if it stopped (crash, sleep/hibernate), it starts again.
$trigger = @(
    New-ScheduledTaskTrigger -AtLogOn -User $user
    New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(1) -RepetitionInterval (New-TimeSpan -Minutes 5)
)
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
foreach ($t in @(@{ Name = $StorageTask; Script = 'run-storage.ps1' }, @{ Name = $AppTask; Script = 'run-app.ps1' })) {
    $action = New-ScheduledTaskAction -Execute 'powershell.exe' -WorkingDirectory $Root `
        -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$PSScriptRoot\$($t.Script)`""
    Register-ScheduledTask -TaskName $t.Name -Action $action -Trigger $trigger -Settings $settings `
        -Principal $principal -Description 'tofes local environment' -Force | Out-Null
    Write-Host "==> Registered scheduled task $($t.Name)"
}

if (-not (Test-Port 8333)) { Start-ScheduledTask -TaskName $StorageTask }
$deadline = (Get-Date).AddSeconds(60)
while (-not (Test-Port 8333) -and (Get-Date) -lt $deadline) { Start-Sleep -Seconds 1 }
if (-not (Test-Port 8333)) { throw "Storage did not start. See $LogDir\storage.log" }
Write-Host '==> Storage is listening on http://localhost:8333'

# 4. Database
$psql = Join-Path $PgBin 'psql.exe'
if (-not (Test-Path $psql)) { throw "psql not found at $psql. Install PostgreSQL 18 first." }
if ((Get-Service $PgService).Status -ne 'Running') { Start-Service $PgService }

$pwFile = Join-Path $LocalDir 'postgres-superuser-password.txt'
if (Test-Path $pwFile) {
    $env:PGPASSWORD = (Get-Content $pwFile -Raw).Trim()
} elseif (-not $env:PGPASSWORD) {
    throw ('The postgres superuser password is unknown. Either set $env:PGPASSWORD, or reset it ' +
        '(as administrator) with scripts\reset-postgres-password.ps1, then run this script again.')
}
function Invoke-Psql([string]$Sql) {
    $out = & $psql -h localhost -U postgres -d postgres -w -tAc $Sql
    if ($LASTEXITCODE -ne 0) { throw "psql failed: $Sql" }
    return $out
}
if (-not (Invoke-Psql "select 1 from pg_roles where rolname = 'tofes'")) {
    Invoke-Psql "create role tofes login password 'tofes'" | Out-Null
    Write-Host '==> Created database role tofes'
}
if (-not (Invoke-Psql "select 1 from pg_database where datname = 'tofes'")) {
    Invoke-Psql 'create database tofes owner tofes' | Out-Null
    Write-Host '==> Created database tofes'
}
Remove-Item Env:\PGPASSWORD

# 5. App
& "$PSScriptRoot\deploy-local.ps1"
