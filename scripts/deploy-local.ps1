# Builds tofes in release mode and (re)starts the always-on local version at http://localhost:8080.
# Run it whenever you want the always-on version to pick up your latest code.

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\common.ps1"

Push-Location $Root
try {
    Write-Host '==> Building release (cargo leptos build --release)'
    cargo leptos build --release
    if ($LASTEXITCODE -ne 0) { throw 'build failed' }
} finally { Pop-Location }

Write-Host '==> Stopping the running app'
Stop-ScheduledTask -TaskName $AppTask -ErrorAction SilentlyContinue
Get-Process tofes -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -like "$AppDir*" } | Stop-Process -Force
Start-Sleep -Seconds 1

Write-Host '==> Copying build to .local\app'
New-Item -ItemType Directory -Force $AppDir | Out-Null
Copy-Item (Join-Path $Root 'target\release\tofes.exe') $AppDir -Force
if (Test-Path (Join-Path $AppDir 'site')) { Remove-Item -Recurse -Force (Join-Path $AppDir 'site') }
Copy-Item (Join-Path $Root 'target\site') (Join-Path $AppDir 'site') -Recurse

Write-Host '==> Starting the app'
Start-ScheduledTask -TaskName $AppTask
$r = Wait-Http "http://$AppAddr/healthz" 90
if ($r -and [int]$r.StatusCode -eq 200) {
    Write-Host "OK: tofes is running at http://localhost:8080" -ForegroundColor Green
} else {
    Write-Warning "The app did not report healthy. See $LogDir\app.log"
    exit 1
}
