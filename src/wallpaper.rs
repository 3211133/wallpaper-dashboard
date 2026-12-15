use std::error::Error;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

type AppResult<T> = Result<T, Box<dyn Error>>;

#[cfg(windows)]
pub fn current_wallpaper_path() -> AppResult<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    const SPI_GETDESKWALLPAPER: u32 = 0x0073;
    const MAX_PATH_CHARS: usize = 260;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut u16, flags: u32) -> i32;
    }

    let mut current = vec![0u16; MAX_PATH_CHARS];
    // SAFETY: current is writable storage for MAX_PATH UTF-16 code units.
    let succeeded = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            current.len() as u32,
            current.as_mut_ptr(),
            0,
        )
    };
    if succeeded == 0 {
        return Err(format!(
            "Windows could not read the current wallpaper path: {}",
            std::io::Error::last_os_error()
        )
        .into());
    }
    let end = current
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(current.len());
    Ok(PathBuf::from(std::ffi::OsString::from_wide(
        &current[..end],
    )))
}

#[cfg(windows)]
pub fn set_wallpaper(path: &Path) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    const SPI_SETDESKWALLPAPER: u32 = 0x0014;
    const SPI_GETDESKWALLPAPER: u32 = 0x0073;
    const SPIF_UPDATEINIFILE: u32 = 0x01;
    const SPIF_SENDCHANGE: u32 = 0x02;
    const MAX_PATH_CHARS: usize = 260;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut u16, flags: u32) -> i32;
    }

    let absolute = fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve {}: {error}", path.display()))?;
    let mut wide: Vec<u16> = absolute
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is a valid, nul-terminated UTF-16 path for this API call.
    let succeeded = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_mut_ptr(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if succeeded == 0 {
        return Err(format!(
            "Windows could not apply the wallpaper: {}",
            std::io::Error::last_os_error()
        )
        .into());
    }

    let mut current = vec![0u16; MAX_PATH_CHARS];
    // SAFETY: `current` is writable storage for MAX_PATH UTF-16 code units.
    let verified = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            current.len() as u32,
            current.as_mut_ptr(),
            0,
        )
    };
    if verified == 0 {
        return Err(format!(
            "Windows applied the wallpaper but could not verify its path: {}",
            std::io::Error::last_os_error()
        )
        .into());
    }
    let end = current
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(current.len());
    let current_path = String::from_utf16(&current[..end])
        .map_err(|error| format!("Windows returned an invalid wallpaper path: {error}"))?;
    let expected_path = absolute.to_string_lossy();
    if !current_path.eq_ignore_ascii_case(expected_path.as_ref()) {
        return Err(format!(
            "Windows reported wallpaper '{}', expected '{}'",
            current_path, expected_path
        )
        .into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn current_wallpaper_path() -> AppResult<PathBuf> {
    Err("wallpaper query is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn set_wallpaper(_path: &Path) -> AppResult<()> {
    Err("wallpaper application is supported only on Windows".into())
}
