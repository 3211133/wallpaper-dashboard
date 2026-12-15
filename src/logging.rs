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
        let directory = PathBuf::from(LOG_DIR);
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
            json_string(&timestamp_utc()),
            json_string(level),
            json_string(event),
            json_string(&self.run_id),
            self.pid,
            json_string(&self.command),
            json_string(&message),
        );
        let record_bytes = record.as_bytes();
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

fn json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character <= '\u{001f}' => {
                escaped.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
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
