$ErrorActionPreference = 'Stop'

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$application = Join-Path $projectRoot 'target\release\wallpaper-dashboard.exe'
if (-not (Test-Path -LiteralPath $application -PathType Leaf)) {
    throw "Build the application first: $application"
}

$testRoot = Join-Path $projectRoot (Join-Path 'target' ("log-rollover-validation-" + [Guid]::NewGuid().ToString('N')))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$logDirectory = Join-Path $testRoot 'logs'
$activeLog = Join-Path $logDirectory 'wallpaper-dashboard.jsonl'
$utf8 = [System.Text.UTF8Encoding]::new($false)
$maximumBytes = 1048576

function New-RecordJson([string]$runId, [string]$eventName, [string]$message) {
    $record = [ordered]@{
        timestamp = '2026-12-13T00:00:00.000Z'
        level = 'INFO'
        event = $eventName
        run_id = $runId
        pid = 1
        command = 'render'
        message = $message
    }
    return ($record | ConvertTo-Json -Compress)
}

function Assert-Condition([bool]$condition, [string]$message) {
    if (-not $condition) { throw $message }
}

Push-Location -LiteralPath $testRoot
try {
    & $application init | Out-Null
    Assert-Condition ($LASTEXITCODE -eq 0) 'Application init failed.'

    $seedLines = [System.Collections.Generic.List[string]]::new()
    $message = 'f' * 128
    $fixtureLine = New-RecordJson 'fixture-current' 'fixture.fill' $message
    $fixtureLineBytes = [System.Text.Encoding]::UTF8.GetByteCount($fixtureLine + "`n")
    $seedSize = 0
    while (($seedSize + $fixtureLineBytes) -le 1048400) {
        $seedLines.Add($fixtureLine)
        $seedSize += $fixtureLineBytes
    }
    Assert-Condition (($seedSize -lt $maximumBytes) -and ($seedSize -gt 1048000)) "Could not seed a near-limit log: $seedSize bytes."
    [System.IO.File]::WriteAllText($activeLog, ([string]::Join("`n", $seedLines) + "`n"), $utf8)

    foreach ($generation in 1..3) {
        $backup = Join-Path $logDirectory "wallpaper-dashboard.jsonl.$generation"
        $sentinel = New-RecordJson "fixture-generation-$generation" 'fixture.sentinel' "generation $generation"
        [System.IO.File]::WriteAllText($backup, ($sentinel + "`n"), $utf8)
    }

    & $application render | Out-Null
    Assert-Condition ($LASTEXITCODE -eq 0) 'Application render failed during rollover validation.'

    $logFiles = @($activeLog) + @(1..3 | ForEach-Object { Join-Path $logDirectory "wallpaper-dashboard.jsonl.$_" })
    foreach ($file in $logFiles) {
        Assert-Condition (Test-Path -LiteralPath $file -PathType Leaf) "Expected rotated log file is missing: $file"
    }
    $activeSize = (Get-Item -LiteralPath $activeLog).Length
    Assert-Condition ($activeSize -le $maximumBytes) "Active log exceeds the limit: $activeSize bytes."

    $allRecords = [System.Collections.Generic.List[object]]::new()
    foreach ($file in $logFiles) {
        foreach ($line in [System.IO.File]::ReadAllLines($file, $utf8)) {
            if ([string]::IsNullOrWhiteSpace($line)) { continue }
            $allRecords.Add(($line | ConvertFrom-Json -ErrorAction Stop))
        }
    }

    Assert-Condition (($allRecords | Where-Object run_id -eq 'fixture-generation-3').Count -eq 0) 'Oldest generation was not discarded.'
    Assert-Condition (($allRecords | Where-Object run_id -eq 'fixture-generation-1').Count -gt 0) 'Prior .1 generation was not retained.'
    Assert-Condition (($allRecords | Where-Object run_id -eq 'fixture-generation-2').Count -gt 0) 'Prior .2 generation was not retained as .3.'

    $started = $allRecords | Where-Object { $_.event -eq 'command.started' -and $_.command -eq 'render' -and $_.run_id -ne 'fixture' } | Select-Object -First 1
    Assert-Condition ($null -ne $started) 'No command.started record was found.'
    $sameRun = @($allRecords | Where-Object run_id -eq $started.run_id)
    Assert-Condition (($sameRun | Where-Object event -eq 'command.started').Count -eq 1) 'command.started was not recorded exactly once.'
    Assert-Condition (($sameRun | Where-Object event -eq 'command.completed').Count -eq 1) 'command.completed was not recorded exactly once.'

    Write-Output "PASS: rollover at near-limit size; active=$activeSize bytes; 3 backups retained; JSONL records parsed."
    Write-Output "Artifacts: $testRoot"
}
finally {
    Pop-Location
}
