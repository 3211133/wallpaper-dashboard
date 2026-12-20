use crate::data::json::quote;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LOG_DIR: &str = "logs";
const LOG_NAME: &str = "wallpaper-dashboard.jsonl";
const MAX_LOG_BYTES: u64 = 1_048_576;
const MAX_BACKUPS: usize = 3;
const MAX_MESSAGE_CHARS: usize = 2048;
const MAX_COMMAND_CHARS: usize = 128;

pub struct Logger {
    path: PathBuf,
    debug_enabled: bool,
    run_id: String,
    pid: u32,
    command: String,
}

impl Logger {
    pub fn new(debug_enabled: bool, command: String) -> io::Result<Self> {
        let directory = crate::paths::data(LOG_DIR);
        fs::create_dir_all(&directory)?;
        let path = directory.join(LOG_NAME);
        let pid = std::process::id();
        let timestamp = timestamp_utc();
        let compact_time: String = timestamp
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .collect();
        Ok(Self {
            path,
            debug_enabled,
            run_id: format!("{compact_time}-{pid}"),
            pid,
            command: truncate(&command, MAX_COMMAND_CHARS),
        })
    }

    /// A logger that writes to `path`, for tests that must not touch the
    /// real log.
    #[cfg(test)]
    pub fn to_file(path: PathBuf) -> Self {
        Self {
            path,
            debug_enabled: false,
            run_id: "test".to_owned(),
            pid: std::process::id(),
            command: "test".to_owned(),
        }
    }

    pub fn debug(&mut self, event: &str, message: &str) -> io::Result<()> {
        if self.debug_enabled {
            self.write("DEBUG", event, message)?;
        }
        Ok(())
    }

    pub fn info(&mut self, event: &str, message: &str) -> io::Result<()> {
        self.write("INFO", event, message)
    }

    pub fn error(&mut self, event: &str, message: &str) -> io::Result<()> {
        self.write("ERROR", event, message)
    }

    fn write(&mut self, level: &str, event: &str, message: &str) -> io::Result<()> {
        let message = truncate(message, MAX_MESSAGE_CHARS);
        let record = format!(
            "{{\"timestamp\":{},\"level\":{},\"event\":{},\"run_id\":{},\"pid\":{},\"command\":{},\"message\":{}}}\n",
            quote(&timestamp_utc()),
            quote(level),
            quote(event),
            quote(&self.run_id),
            self.pid,
            quote(&self.command),
            quote(&message),
        );
        let record_bytes = record.as_bytes();
        // The minute update and the hourly data refresh can log at the same
        // moment; the lock keeps one process from rotating the file while the
        // other is writing to it.
        let _lock = LogLock::acquire();
        let current_size = fs::metadata(&self.path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        if current_size > 0
            && current_size.saturating_add(record_bytes.len() as u64) > MAX_LOG_BYTES
        {
            self.rotate()?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(record_bytes)?;
        if self.debug_enabled {
            eprint!("{record}");
        }
        Ok(())
    }

    fn rotate(&self) -> io::Result<()> {
        for generation in (1..=MAX_BACKUPS).rev() {
            let source = if generation == 1 {
                self.path.clone()
            } else {
                backup_path(&self.path, generation - 1)
            };
            let destination = backup_path(&self.path, generation);
            remove_if_exists(&destination)?;
            if source.exists() {
                fs::rename(source, destination)?;
            }
        }
        Ok(())
    }
}

/// A machine-wide named mutex held while checking, rotating and appending.
/// If it cannot be taken within a few seconds the record is written anyway:
/// a rare race is better than a lost record.
#[cfg(windows)]
struct LogLock(*mut std::ffi::c_void);

#[cfg(windows)]
impl LogLock {
    fn acquire() -> Option<Self> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateMutexW(
                attributes: *mut c_void,
                initial_owner: i32,
                name: *const u16,
            ) -> *mut c_void;
            fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
            fn CloseHandle(handle: *mut c_void) -> i32;
        }
        const WAIT_OBJECT_0: u32 = 0;
        const WAIT_ABANDONED: u32 = 0x80;
        let name: Vec<u16> = "Local\\wallpaper-dashboard-log\0".encode_utf16().collect();
        // SAFETY: `name` is NUL-terminated; the handle is closed on every path.
        unsafe {
            let handle = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            match WaitForSingleObject(handle, 5_000) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self(handle)),
                _ => {
                    CloseHandle(handle);
                    None
                }
            }
        }
    }
}

#[cfg(windows)]
impl Drop for LogLock {
    fn drop(&mut self) {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn ReleaseMutex(handle: *mut std::ffi::c_void) -> i32;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: the handle is an owned, acquired mutex.
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

#[cfg(not(windows))]
struct LogLock;

#[cfg(not(windows))]
impl LogLock {
    fn acquire() -> Option<Self> {
        None
    }
}

fn backup_path(path: &Path, generation: usize) -> PathBuf {
    let name = format!("{LOG_NAME}.{generation}");
    path.with_file_name(name)
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let clipped: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{clipped}…")
    } else {
        clipped
    }
}

fn timestamp_utc() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let days = (duration.as_secs() / 86_400) as i64;
    let seconds = duration.as_secs() % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = seconds / 3_600;
    let minute = (seconds % 3_600) / 60;
    let second = seconds % 60;
    let millis = duration.subsec_millis();
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted = days_since_epoch + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}
