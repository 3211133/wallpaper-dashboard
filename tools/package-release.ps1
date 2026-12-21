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

# Only what someone using the release needs, listed one by one: a folder
# copied whole would also carry whatever is added to it later, such as the
# development notes in docs\. Personal settings (data-sources.ini with the
# secret calendar address, dashboard.ini, bluetooth-devices.ini), data\ and
# logs\ are never included.
$files = [ordered]@{
  'fonts\DotGothic16-Regular.ttf'          = 'fonts\DotGothic16-Regular.ttf'
  'fonts\OFL.txt'                          = 'fonts\OFL.txt'
  'layouts\calendar-dashboard.xml'         = 'layouts\calendar-dashboard.xml'
  'layouts\calendar-dashboard.compiled.xml' = 'layouts\calendar-dashboard.compiled.xml'
  'layouts\layout-v2.xsd'                  = 'layouts\layout-v2.xsd'
  'examples\data-sources.ini.example'      = 'examples\data-sources.ini.example'
  'examples\bluetooth-devices.ini.example' = 'examples\bluetooth-devices.ini.example'
  'docs\user-guide.md'                     = 'README.md'
  'LICENSE'                                = 'LICENSE'
}
foreach ($source in $files.Keys) {
  $target = Join-Path $stage $files[$source]
  New-Item -ItemType Directory -Force (Split-Path -Parent $target) | Out-Null
  Copy-Item (Join-Path $root $source) $target
}

# A path under a user's profile in any packed file, the executables
# included, is a leak of that user's name: refuse to pack it. A build by hand
# needs the same RUSTFLAGS as release.yml to pass.
$leaks = Get-ChildItem -Recurse -File $stage |
  Where-Object { $_.Extension -ne '.ttf' } |
  Select-String -Pattern '[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s]+' |
  Where-Object { $_.Matches[0].Value -notmatch '[\\/](Public|Default|<[^>]*>)$' }
if ($leaks) {
  $leaks | ForEach-Object { Write-Output "$($_.Path):$($_.LineNumber): $($_.Line.Trim())" }
  throw 'a packed file names a user profile path; remove it before releasing'
}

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
