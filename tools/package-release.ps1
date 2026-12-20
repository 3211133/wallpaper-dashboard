# Packs a release build into dist\wallpaper-dashboard-<version>-windows-x64.zip
# and writes its checksum to dist\SHA256SUMS.txt.
# Used by .github/workflows/release.yml; can also be run by hand after
# `cargo build --release`.
#   powershell -ExecutionPolicy Bypass -File tools\package-release.ps1 [-Version 0.1.0]
# Without -Version the version comes from Cargo.toml.
param([string]$Version)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
  $line = Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
  if (-not $line) { throw 'cannot find the version in Cargo.toml' }
  $Version = $line.Matches[0].Groups[1].Value
}

$name = "wallpaper-dashboard-$Version-windows-x64"
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

# Executables. The tasks start hidden-launcher.exe next to the dashboard.
foreach ($exe in 'wallpaper-dashboard.exe', 'hidden-launcher.exe') {
  $built = Join-Path $root "target\release\$exe"
  if (-not (Test-Path $built)) { throw "missing $built; run cargo build --release first" }
  Copy-Item $built $stage
}

# What the program reads relative to its working folder, plus the setup
# templates and documentation. Personal settings (data-sources.ini with the
# secret calendar address, dashboard.ini, bluetooth-devices.ini), data\ and
# logs\ are never included.
Copy-Item -Recurse fonts, layouts, examples, docs, tools $stage
Copy-Item README.md, LICENSE $stage
Remove-Item (Join-Path $stage 'tools\package-release.ps1')

$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
# Entries are added one by one with '/' separators: Windows PowerShell 5.1
# would otherwise write '\', which some unzip tools mishandle.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
try {
  foreach ($file in Get-ChildItem -Recurse -File $stage) {
    $entry = $name + '/' + $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry, 'Optimal')
  }
} finally {
  $archive.Dispose()
}
Remove-Item -Recurse -Force $stage

# SHA256SUMS.txt in the format `sha256sum --check` reads (LF line ending), so
# a downloaded zip can be compared with the published checksum.
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), "$hash  $name.zip`n")
Write-Output $zip
