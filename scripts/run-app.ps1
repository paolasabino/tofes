# Runs the always-on local build of tofes (from .local\app) in the foreground.
# Started at sign-in by the `tofes-app` scheduled task; logs go to .local\logs\app.log.
# Database/storage settings come from .env in the project root.

. "$PSScriptRoot\common.ps1"

$env:LEPTOS_ENV          = 'PROD'
$env:LEPTOS_OUTPUT_NAME  = 'tofes'
$env:LEPTOS_SITE_ROOT    = Join-Path $AppDir 'site'
$env:LEPTOS_SITE_PKG_DIR = 'pkg'
$env:LEPTOS_SITE_ADDR    = $AppAddr
$env:LEPTOS_RELOAD_PORT  = '3001'

Set-Location $Root   # so the app finds .env
$log = Join-Path $LogDir 'app.log'
cmd /c "`"$(Join-Path $AppDir 'tofes.exe')`" >> `"$log`" 2>&1"
