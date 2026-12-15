param(
    [string]$Path = (Join-Path $PSScriptRoot '..\wallpaper.bmp')
)

$ErrorActionPreference = 'Stop'
$targetPath = (Resolve-Path -LiteralPath $Path).Path
$changed = $false

if (-not ('DesktopWallpaperNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[ComImport]
[Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IDesktopWallpaperNative
{
    [PreserveSig]
    int SetWallpaper(
        [MarshalAs(UnmanagedType.LPWStr)] string monitorID,
        [MarshalAs(UnmanagedType.LPWStr)] string wallpaper);

    [PreserveSig]
    int GetWallpaper(
        [MarshalAs(UnmanagedType.LPWStr)] string monitorID,
        out IntPtr wallpaper);
}

public static class DesktopWallpaperNative
{
    private static readonly Guid ClassId = new Guid("C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD");

    private static IDesktopWallpaperNative Create()
    {
        var type = Type.GetTypeFromCLSID(ClassId, true);
        return (IDesktopWallpaperNative)Activator.CreateInstance(type);
    }

    public static void SetWallpaper(string path)
    {
        var desktop = Create();
        try
        {
            Marshal.ThrowExceptionForHR(desktop.SetWallpaper(null, path));
        }
        finally
        {
            Marshal.ReleaseComObject(desktop);
        }
    }

    public static string GetWallpaper()
    {
        var desktop = Create();
        IntPtr path = IntPtr.Zero;
        try
        {
            int result = desktop.GetWallpaper(null, out path);
            Marshal.ThrowExceptionForHR(result);
            return path == IntPtr.Zero ? String.Empty : Marshal.PtrToStringUni(path);
        }
        finally
        {
            if (path != IntPtr.Zero)
                Marshal.FreeCoTaskMem(path);
            Marshal.ReleaseComObject(desktop);
        }
    }
}
'@
}

$previousPath = [DesktopWallpaperNative]::GetWallpaper()
if ([string]::IsNullOrWhiteSpace($previousPath)) {
    throw 'IDesktopWallpaper did not return a single current wallpaper path; refusing to change it.'
}

try {
    [DesktopWallpaperNative]::SetWallpaper($targetPath)
    $changed = $true
    $actualPath = [DesktopWallpaperNative]::GetWallpaper()

    if (-not $actualPath.Equals($targetPath, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Windows reported wallpaper '$actualPath', expected '$targetPath'."
    }

    Write-Output "previous_path=$previousPath"
    Write-Output "current_path=$actualPath"
    Write-Output 'PASS: IDesktopWallpaper returned the expected current path.'
}
catch {
    $failure = $_
    if ($changed) {
        try {
            [DesktopWallpaperNative]::SetWallpaper($previousPath)
            Write-Warning "Restored previous wallpaper path: $previousPath"
        }
        catch {
            Write-Warning "Could not restore previous wallpaper path '$previousPath': $_"
        }
    }

    Write-Error $failure
    exit 1
}
