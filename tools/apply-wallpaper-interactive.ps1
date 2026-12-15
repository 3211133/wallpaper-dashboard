$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$application = Join-Path $projectRoot 'target\release\wallpaper-dashboard.exe'
$config = Join-Path $projectRoot 'dashboard.ini'
$output = Join-Path $projectRoot 'wallpaper.bmp'
$logPath = Join-Path $projectRoot 'logs\wallpaper-dashboard.jsonl'
if (-not (Test-Path -LiteralPath $application -PathType Leaf)) { throw "Build first: $application" }
if (-not (Test-Path -LiteralPath $config -PathType Leaf)) { throw "Configuration is missing: $config" }

$userId = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$taskName = 'WallpaperDashboard-ApplyOnce-' + [Guid]::NewGuid().ToString('N')
$arguments = 'update --config "{0}" --output "{1}"' -f $config, $output
$action = New-ScheduledTaskAction -Execute $application -Argument $arguments -WorkingDirectory $projectRoot
$principal = New-ScheduledTaskPrincipal -UserId $userId -LogonType Interactive -RunLevel Limited
$registered = $false
$applySucceeded = $false
$runId = $null
$lastTaskResult = $null

try {
    Register-ScheduledTask -TaskName $taskName -Action $action -Principal $principal `
        -Description 'Temporary one-shot wallpaper application verification' | Out-Null
    $registered = $true
    $startedAt = [DateTimeOffset]::UtcNow
    Start-ScheduledTask -TaskName $taskName

    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    $matchingRecords = @()
    $taskState = 'Unknown'
    do {
        Start-Sleep -Milliseconds 400
        $taskState = (Get-ScheduledTask -TaskName $taskName).State.ToString()
        if (Test-Path -LiteralPath $logPath -PathType Leaf) {
            $records = [System.IO.File]::ReadAllLines($logPath) |
                Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
                ForEach-Object { $_ | ConvertFrom-Json -ErrorAction Stop }
            $startedRecord = $records |
                Where-Object {
                    $_.event -eq 'command.started' -and $_.command -eq 'update' -and
                    ([DateTimeOffset]::Parse($_.timestamp).UtcDateTime -ge $startedAt.UtcDateTime.AddSeconds(-2))
                } |
                Select-Object -Last 1
            if ($null -ne $startedRecord) {
                $runId = $startedRecord.run_id
                $matchingRecords = @($records | Where-Object run_id -eq $runId)
                $terminalEvent = $matchingRecords | Where-Object { $_.event -in @('command.completed', 'command.failed') } | Select-Object -Last 1
                if ($null -ne $terminalEvent -and $taskState -ne 'Running') { break }
            }
            if ([DateTime]::UtcNow -ge $deadline) { break }
        }
    } while ([DateTime]::UtcNow -lt $deadline)

    $taskInfo = Get-ScheduledTaskInfo -TaskName $taskName
    $lastTaskResult = $taskInfo.LastTaskResult
    if ($null -eq $runId) {
        throw "The one-shot task did not produce an update start record within 30 seconds. TaskResult=$lastTaskResult State=$taskState"
    }
    $failed = $matchingRecords | Where-Object event -eq 'command.failed' | Select-Object -Last 1
    $completed = $matchingRecords | Where-Object event -eq 'command.completed' | Select-Object -Last 1
    if ($null -ne $failed) { throw "Wallpaper update failed in the interactive task: $($failed.message)" }
    if ($null -eq $completed) { throw "The app did not record command.completed. TaskResult=$lastTaskResult State=$taskState" }
    if ($lastTaskResult -ne 0) { throw "The app logged completion but Task Scheduler returned $lastTaskResult." }
    $applySucceeded = $true
}
finally {
    if ($registered) {
        Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction Stop
    }
}

if (-not $applySucceeded) { throw 'Wallpaper application was not confirmed.' }
Write-Output "PASS: wallpaper path readback matched; interactive task run_id=$runId; Task Scheduler result=$lastTaskResult; temporary task removed."
