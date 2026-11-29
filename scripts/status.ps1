# Shows the state of the local environment.

. "$PSScriptRoot\common.ps1"

$pg = Get-Service $PgService -ErrorAction SilentlyContinue
"PostgreSQL service : $(if ($pg) { "$($pg.Status) ($($pg.StartType))" } else { 'not installed' })"
foreach ($t in $StorageTask, $AppTask) {
    $task = Get-ScheduledTask -TaskName $t -ErrorAction SilentlyContinue
    "{0,-19}: {1}" -f "Task $t", $(if ($task) { $task.State } else { 'not registered' })
}
"S3 API :8333       : $(if (Test-Port 8333) { 'listening' } else { 'down' })"
$r = Wait-Http "http://$AppAddr/healthz" 3
"App /healthz       : $(if ($r) { [int]$r.StatusCode } else { 'no response' })"
