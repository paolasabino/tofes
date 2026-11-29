# Runs the local S3-compatible storage (SeaweedFS) in the foreground.
# Started at sign-in by the `tofes-storage` scheduled task; logs go to .local\logs\storage.log.

. "$PSScriptRoot\common.ps1"

New-Item -ItemType Directory -Force $SeaweedData | Out-Null
$log = Join-Path $LogDir 'storage.log'

# Only listen on localhost. Volume server moved off 8080 so the app can use it.
$weedArgs = @(
    'server',
    "-dir=`"$SeaweedData`"",
    '-ip=127.0.0.1', '-ip.bind=127.0.0.1',
    '-master.port=9333', '-volume.port=18080', '-filer.port=8888',
    '-s3', '-s3.port=8333', "-s3.config=`"$SeaweedConfig`""
) -join ' '

cmd /c "`"$SeaweedExe`" $weedArgs >> `"$log`" 2>&1"
