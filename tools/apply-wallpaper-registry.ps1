param(
    [string]$Path = (Join-Path $PSScriptRoot '..\wallpaper.bmp')
)

$ErrorActionPreference = 'Stop'
$desktopKey = 'HKCU:\Control Panel\Desktop'
$previousPath = (Get-ItemProperty -LiteralPath $desktopKey).Wallpaper
$targetPath = (Resolve-Path -LiteralPath $Path).Path
$changed = $false

if (-not ('WallpaperRegistryNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class WallpaperRegistryNative
{
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SystemParametersInfoW(
        uint action,
        uint parameter,
        StringBuilder value,
        uint flags);

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(
        IntPtr window,
        uint message,
        UIntPtr wParam,
        string lParam,
        uint flags,
        uint timeout,
        out UIntPtr result);
}
'@
}

function Send-DesktopChangeNotification {
    $nativeResult = [UIntPtr]::Zero
    $status = [WallpaperRegistryNative]::SendMessageTimeout(
        [IntPtr]::new(65535),
        0x001A,
        [UIntPtr]::Zero,
        'Control Panel\Desktop',
        0x0002,
        5000,
        [ref]$nativeResult)

    if ($status -eq [IntPtr]::Zero) {
        $code = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($code)
    }
}

try {
    Set-ItemProperty -LiteralPath $desktopKey -Name Wallpaper -Value $targetPath
    $changed = $true
    Send-DesktopChangeNotification

    $getBuffer = [System.Text.StringBuilder]::new(260)
    if (-not [WallpaperRegistryNative]::SystemParametersInfoW(0x0073, 260, $getBuffer, 0)) {
        $code = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw [ComponentModel.Win32Exception]::new($code)
    }

    $actualPath = $getBuffer.ToString()
    if (-not $actualPath.Equals($targetPath, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows reported wallpaper '$actualPath', expected '$targetPath'."
    }

    Write-Output "registry_path=$((Get-ItemProperty -LiteralPath $desktopKey).Wallpaper)"
    Write-Output "session_path=$actualPath"
    Write-Output 'PASS: Windows reports the expected wallpaper path after registry update notification.'
}
catch {
    $failure = $_
    if ($changed) {
        try {
            Set-ItemProperty -LiteralPath $desktopKey -Name Wallpaper -Value $previousPath
            Send-DesktopChangeNotification
            Write-Warning "Restored previous wallpaper path: $previousPath"
        }
        catch {
            Write-Warning "Could not fully restore previous wallpaper setting '$previousPath': $_"
        }
    }

    Write-Error $failure
    exit 1
}
