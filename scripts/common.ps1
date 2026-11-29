# Shared settings for the local (native Windows) environment. Dot-sourced by the other scripts.

$ProgressPreference = 'SilentlyContinue'   # progress bars make Invoke-WebRequest very slow

$Root          = Split-Path -Parent $PSScriptRoot
$LocalDir      = Join-Path $Root '.local'            # git-ignored: binaries, data, logs
$LogDir        = Join-Path $LocalDir 'logs'
$AppDir        = Join-Path $LocalDir 'app'           # the always-on release build
$SeaweedDir    = Join-Path $LocalDir 'seaweedfs'
$SeaweedExe    = Join-Path $SeaweedDir 'weed.exe'
$SeaweedData   = Join-Path $LocalDir 'storage-data'
$SeaweedConfig = Join-Path $Root 'config\seaweedfs-s3.json'
$SeaweedVersion = '4.55'

$AppTask     = 'tofes-app'
$StorageTask = 'tofes-storage'
$AppAddr     = '127.0.0.1:8080'

$PgService = 'postgresql-x64-18'
$PgBin     = 'C:\Program Files\PostgreSQL\18\bin'

foreach ($d in $LocalDir, $LogDir) { New-Item -ItemType Directory -Force $d | Out-Null }

function Wait-Http([string]$Url, [int]$Seconds = 60) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        try {
            $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 3 $Url
            return $r
        } catch {
            if ($_.Exception.Response) { return $_.Exception.Response }
            Start-Sleep -Seconds 1
        }
    }
    return $null
}

function Test-Port([int]$Port) {
    $c = New-Object Net.Sockets.TcpClient
    try { $c.Connect('127.0.0.1', $Port); return $true } catch { return $false } finally { $c.Dispose() }
}
