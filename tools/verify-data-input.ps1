$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$application = Join-Path $projectRoot 'target\release\wallpaper-dashboard.exe'
if (-not (Test-Path -LiteralPath $application -PathType Leaf)) {
    throw "Build the application first: $application"
}

$testRoot = Join-Path $projectRoot (Join-Path 'target' ("data-input-validation-" + [Guid]::NewGuid().ToString('N')))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$utf8 = [System.Text.UTF8Encoding]::new($false)
$timestamp = '2026-12-13T20:00:00+09:00'
$cases = @(
    @{ Name = 'unsupported-version'; Json = "{`"schema_version`":2,`"generated_at`":`"$timestamp`",`"items`":[]}" },
    @{ Name = 'duplicate-key'; Json = "{`"schema_version`":1,`"schema_version`":1,`"generated_at`":`"$timestamp`",`"items`":[]}" },
    @{ Name = 'malformed-json'; Json = '{"schema_version":1,' }
)

Push-Location -LiteralPath $testRoot
try {
    & $application init | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Application init failed.' }

    foreach ($case in $cases) {
        $dataPath = Join-Path $testRoot "$($case.Name).json"
        [System.IO.File]::WriteAllText($dataPath, $case.Json, $utf8)
        $output = & $application render --data $dataPath 2>&1
        $exitCode = $LASTEXITCODE
        if ($exitCode -eq 0) { throw "Invalid input '$($case.Name)' unexpectedly succeeded." }
        Write-Output "PASS: $($case.Name) rejected with exit code $exitCode."
    }

    $records = [System.IO.File]::ReadAllLines((Join-Path $testRoot 'logs\wallpaper-dashboard.jsonl'), $utf8) |
        Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
        ForEach-Object { $_ | ConvertFrom-Json -ErrorAction Stop }
    $failed = @($records | Where-Object event -eq 'command.failed').Count
    $completed = @($records | Where-Object event -eq 'command.completed').Count
    if ($failed -ne $cases.Count) { throw "Expected $($cases.Count) failure records, found $failed." }
    if ($completed -ne 1) { throw "Expected only the init completion record, found $completed." }
    Write-Output 'PASS: every invalid invocation has one command.failed and no command.completed record.'
    Write-Output "Artifacts: $testRoot"
}
finally {
    Pop-Location
}
