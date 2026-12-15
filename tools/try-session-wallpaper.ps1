param(
    [string]$Path = (Join-Path $PSScriptRoot '..\wallpaper.bmp')
)

$ErrorActionPreference = 'Stop'

try {
    $targetPath = (Resolve-Path -LiteralPath $Path).Path

    if (-not ('WallpaperSessionNative' -as [type])) {
        Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
using System.Text;

public static class WallpaperSessionNative
{
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SystemParametersInfoW(
        uint action,
        uint parameter,
        StringBuilder value,
        uint flags);
}
'@
    }

    $setBuffer = [System.Text.StringBuilder]::new($targetPath)
    if (-not [WallpaperSessionNative]::SystemParametersInfoW(0x0014, 0, $setBuffer, 0x02)) {
        $code = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($code)
    }

    $getBuffer = [System.Text.StringBuilder]::new(260)
    if (-not [WallpaperSessionNative]::SystemParametersInfoW(0x0073, 260, $getBuffer, 0)) {
        $code = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($code)
    }

    $actualPath = $getBuffer.ToString()
    if (-not $actualPath.Equals($targetPath, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows reported wallpaper '$actualPath', expected '$targetPath'."
    }

    $storedPath = (Get-ItemProperty 'HKCU:\Control Panel\Desktop').Wallpaper
    Write-Output "session_path=$actualPath"
    Write-Output "registry_path=$storedPath"
    Write-Output 'PASS: current-session wallpaper path matches (SPIF_SENDCHANGE only; persistence not requested).'
}
catch {
    Write-Error $_
    exit 1
}
