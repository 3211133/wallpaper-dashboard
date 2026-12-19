# Checks a layout XML against layouts/layout-v2.xsd with .NET, as an editor
# would. compile-layout is still the final check (numeric ranges, sizes).
#   powershell -ExecutionPolicy Bypass -File tools\validate-layout.ps1 [layout.xml ...]
param([string[]]$Files = @('layouts\calendar-dashboard.xml'))

$root = Split-Path -Parent $PSScriptRoot
$schemas = New-Object System.Xml.Schema.XmlSchemaSet
[void]$schemas.Add($null, (Join-Path $root 'layouts\layout-v2.xsd'))
$schemas.Compile()

$failed = $false
foreach ($file in $Files) {
  $path = (Resolve-Path $file).Path
  $settings = New-Object System.Xml.XmlReaderSettings
  $settings.ValidationType = 'Schema'
  $settings.Schemas = $schemas
  $problems = New-Object System.Collections.Generic.List[string]
  $settings.add_ValidationEventHandler({
    param($sender, $e)
    $problems.Add("line $($e.Exception.LineNumber): $($e.Message)")
  })
  $reader = [System.Xml.XmlReader]::Create($path, $settings)
  try { while ($reader.Read()) {} } finally { $reader.Close() }
  if ($problems.Count -eq 0) {
    "OK   $file"
  } else {
    $failed = $true
    "FAIL $file"
    $problems | ForEach-Object { "     $_" }
  }
}
if ($failed) { exit 1 }
