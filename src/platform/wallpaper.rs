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

/// One active display, as the shell's per-monitor wallpaper API sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    /// Device path that `IDesktopWallpaper` uses to name the monitor.
    pub id: String,
    pub width: u32,
    pub height: u32,
}

#[cfg(windows)]
mod desktop_wallpaper {
    //! Minimal COM binding for `IDesktopWallpaper` (Windows 8 and later).
    //! Physical monitor sizes need Per-Monitor DPI v2 (Windows 10 1703 and
    //! later); it is looked up at run time so older systems still start.

    use super::{AppResult, Monitor};
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::ptr;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    const CLSID_DESKTOP_WALLPAPER: Guid = Guid(
        0xc2cf_3110,
        0x460e,
        0x4fc1,
        [0xb9, 0xd0, 0x8a, 0x1c, 0x0c, 0x9c, 0xc4, 0xbd],
    );
    const IID_IDESKTOP_WALLPAPER: Guid = Guid(
        0xb92b_56a9,
        0x8b55,
        0x4e14,
        [0x9a, 0x89, 0x01, 0x99, 0xbb, 0xb6, 0xf9, 0x3b],
    );
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_ALL: u32 = 0x17;
    const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;
    /// `DWPOS_FILL`: our images match each monitor, so this never crops.
    const DWPOS_FILL: i32 = 4;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    type This = *mut c_void;

    /// The vtable in declaration order (IUnknown first).
    #[repr(C)]
    struct Vtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(This) -> u32,
        set_wallpaper: unsafe extern "system" fn(This, *const u16, *const u16) -> i32,
        get_wallpaper: unsafe extern "system" fn(This, *const u16, *mut *mut u16) -> i32,
        get_monitor_device_path_at: unsafe extern "system" fn(This, u32, *mut *mut u16) -> i32,
        get_monitor_device_path_count: unsafe extern "system" fn(This, *mut u32) -> i32,
        get_monitor_rect: unsafe extern "system" fn(This, *const u16, *mut Rect) -> i32,
        set_background_color: usize,
        get_background_color: usize,
        set_position: unsafe extern "system" fn(This, i32) -> i32,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            context: u32,
            iid: *const Guid,
            object: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(memory: *mut c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    /// Makes this process Per-Monitor DPI v2 aware when Windows offers it,
    /// so monitor rectangles come back in physical pixels.
    fn become_per_monitor_dpi_aware() {
        const PER_MONITOR_AWARE_V2: isize = -4;
        let user32 = wide("user32.dll");
        // SAFETY: user32 is loaded in every GUI-capable process (we link
        // it); the name is nul-terminated.
        let module = unsafe { GetModuleHandleW(user32.as_ptr()) };
        if module.is_null() {
            return;
        }
        // SAFETY: valid module handle and nul-terminated ASCII name.
        let function =
            unsafe { GetProcAddress(module, c"SetProcessDpiAwarenessContext".as_ptr().cast()) };
        if function.is_null() {
            return;
        }
        type SetContext = unsafe extern "system" fn(isize) -> i32;
        // SAFETY: the export has exactly this signature.
        let set_context: SetContext = unsafe { std::mem::transmute(function) };
        // SAFETY: plain call; failure (already aware) is harmless.
        unsafe { set_context(PER_MONITOR_AWARE_V2) };
    }

    pub struct DesktopWallpaper {
        object: *mut c_void,
        uninitialize: bool,
    }

    fn check(result: i32, what: &str) -> AppResult<()> {
        if result < 0 {
            return Err(format!("{what} failed (HRESULT 0x{:08X})", result as u32).into());
        }
        Ok(())
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Takes ownership of a COM-allocated, nul-terminated UTF-16 string.
    unsafe fn take_string(text: *mut u16) -> String {
        if text.is_null() {
            return String::new();
        }
        // SAFETY: the caller passes a nul-terminated string from the API.
        let length = (0..)
            .take_while(|&index| unsafe { *text.add(index) } != 0)
            .count();
        // SAFETY: `length` code units were just read from this allocation.
        let value = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) });
        // SAFETY: the API allocated the string with the COM task allocator.
        unsafe { CoTaskMemFree(text.cast()) };
        value
    }

    impl DesktopWallpaper {
        pub fn new() -> AppResult<Self> {
            become_per_monitor_dpi_aware();
            // SAFETY: plain call; RPC_E_CHANGED_MODE only means COM was set
            // up by someone else.
            let initialized = unsafe { CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED) };
            if initialized < 0 && initialized != RPC_E_CHANGED_MODE {
                check(initialized, "CoInitializeEx")?;
            }
            let mut object = ptr::null_mut();
            // SAFETY: the GUIDs and out-pointer are valid for the call.
            let created = unsafe {
                CoCreateInstance(
                    &CLSID_DESKTOP_WALLPAPER,
                    ptr::null_mut(),
                    CLSCTX_ALL,
                    &IID_IDESKTOP_WALLPAPER,
                    &mut object,
                )
            };
            let wallpaper = Self {
                object,
                uninitialize: initialized >= 0,
            };
            check(created, "creating IDesktopWallpaper")?;
            Ok(wallpaper)
        }

        fn vtbl(&self) -> &Vtbl {
            // SAFETY: `object` is a live IDesktopWallpaper whose first field
            // is its vtable pointer.
            unsafe { &**(self.object as *const *const Vtbl) }
        }

        pub fn monitors(&self) -> AppResult<Vec<Monitor>> {
            let mut count = 0;
            // SAFETY: valid object and out-pointer.
            check(
                unsafe { (self.vtbl().get_monitor_device_path_count)(self.object, &mut count) },
                "GetMonitorDevicePathCount",
            )?;
            let mut monitors = Vec::new();
            for index in 0..count {
                let mut raw = ptr::null_mut();
                // SAFETY: valid object, index below the count, out-pointer.
                let result = unsafe {
                    (self.vtbl().get_monitor_device_path_at)(self.object, index, &mut raw)
                };
                // SAFETY: the string (if any) is ours to free.
                let id = unsafe { take_string(raw) };
                check(result, "GetMonitorDevicePathAt")?;
                let id_wide = wide(&id);
                let mut rect = Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                // SAFETY: valid object, nul-terminated id, out-pointer.
                let result = unsafe {
                    (self.vtbl().get_monitor_rect)(self.object, id_wide.as_ptr(), &mut rect)
                };
                // A monitor the shell remembers but that is switched off has
                // no rectangle; it gets no wallpaper of its own.
                if result < 0 || rect.right <= rect.left || rect.bottom <= rect.top {
                    continue;
                }
                monitors.push(Monitor {
                    id,
                    width: (rect.right - rect.left) as u32,
                    height: (rect.bottom - rect.top) as u32,
                });
            }
            Ok(monitors)
        }

        pub fn wallpaper(&self, monitor_id: &str) -> AppResult<PathBuf> {
            let id = wide(monitor_id);
            let mut raw = ptr::null_mut();
            // SAFETY: valid object, nul-terminated id, out-pointer.
            let result = unsafe { (self.vtbl().get_wallpaper)(self.object, id.as_ptr(), &mut raw) };
            // SAFETY: the string (if any) is ours to free.
            let path = unsafe { take_string(raw) };
            check(result, "GetWallpaper")?;
            Ok(PathBuf::from(path))
        }

        /// Sets and reads back the wallpaper of one monitor. If Windows
        /// refuses, the monitor keeps the picture it had.
        pub fn set_wallpaper(&self, monitor_id: &str, image: &Path) -> AppResult<PathBuf> {
            let image = plain_path(image);
            let id = wide(monitor_id);
            let path: Vec<u16> = image.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: valid object; FILL is a defined position value.
            check(
                unsafe { (self.vtbl().set_position)(self.object, DWPOS_FILL) },
                "SetPosition",
            )?;
            // SAFETY: valid object and nul-terminated strings.
            check(
                unsafe { (self.vtbl().set_wallpaper)(self.object, id.as_ptr(), path.as_ptr()) },
                "SetWallpaper",
            )?;
            let current = self.wallpaper(monitor_id)?;
            if !current
                .to_string_lossy()
                .eq_ignore_ascii_case(&image.to_string_lossy())
            {
                return Err(format!(
                    "Windows reported wallpaper '{}' for the monitor, expected '{}'",
                    current.display(),
                    image.display()
                )
                .into());
            }
            Ok(image)
        }
    }

    impl Drop for DesktopWallpaper {
        fn drop(&mut self) {
            if !self.object.is_null() {
                // SAFETY: releases the reference CoCreateInstance gave us.
                unsafe { (self.vtbl().release)(self.object) };
            }
            if self.uninitialize {
                // SAFETY: balances our successful CoInitializeEx.
                unsafe { CoUninitialize() };
            }
        }
    }

    /// `fs::canonicalize` gives `\\?\C:\...`; the shell stores plain paths.
    pub fn plain_path(path: &Path) -> PathBuf {
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
        match wide.strip_prefix(prefix.as_slice()) {
            Some(rest) if rest.get(1) == Some(&(b':' as u16)) => {
                PathBuf::from(std::ffi::OsString::from_wide(rest))
            }
            _ => path.to_path_buf(),
        }
    }
}

#[cfg(windows)]
pub use desktop_wallpaper::{plain_path, DesktopWallpaper};

/// Stand-in so callers compile elsewhere; every call fails.
#[cfg(not(windows))]
pub struct DesktopWallpaper;

#[cfg(not(windows))]
impl DesktopWallpaper {
    pub fn new() -> AppResult<Self> {
        Err("per-monitor wallpaper is supported only on Windows".into())
    }
    pub fn monitors(&self) -> AppResult<Vec<Monitor>> {
        Err("per-monitor wallpaper is supported only on Windows".into())
    }
    pub fn wallpaper(&self, _monitor_id: &str) -> AppResult<PathBuf> {
        Err("per-monitor wallpaper is supported only on Windows".into())
    }
    pub fn set_wallpaper(&self, _monitor_id: &str, _image: &Path) -> AppResult<PathBuf> {
        Err("per-monitor wallpaper is supported only on Windows".into())
    }
}

#[cfg(not(windows))]
pub fn plain_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}
