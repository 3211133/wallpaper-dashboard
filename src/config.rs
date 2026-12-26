use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::calendar::{CalendarDate, Holidays};

type AppResult<T> = Result<T, Box<dyn Error>>;
const CONFIG_TEMPLATE: &str = "# Wallpaper Dashboard output size in pixels\n\
# ('render' uses it; 'update' uses each monitor's own size unless wallpaper_mode=single)\n\
width=1920\n\
height=1080\n\
# per-monitor: one image per monitor at its resolution. single: one image for all.\n\
wallpaper_mode=per-monitor\n\
# japan: Japan's national holidays in red. none: no national holidays.\n\
holidays=japan\n\
# Days of your own shown like holidays; repeat the line for more.\n\
# holiday=2026-12-29 年末休み\n";
/// Keys that only the removed JSON v1 panel used.
const REMOVED_KEYS: [&str; 4] = ["title", "subtitle", "status", "accent"];
const MAX_WIDTH: u32 = 7680;
const MAX_HEIGHT: u32 = 4320;

#[derive(Debug)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub wallpaper_mode: WallpaperMode,
    pub holidays: Holidays,
}

/// How `update` applies the wallpaper. Without the key: per monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperMode {
    PerMonitor,
    Single,
}

pub fn initialize(path: &Path) -> AppResult<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                format!("{} already exists; it was not overwritten", path.display())
            } else {
                format!("cannot create {}: {error}", path.display())
            }
        })?;
    file.write_all(CONFIG_TEMPLATE.as_bytes())?;
    println!("Created {}", path.display());
    Ok(())
}

pub fn read_config(path: &Path) -> AppResult<Config> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut width = None;
    let mut height = None;
    let mut wallpaper_mode = WallpaperMode::PerMonitor;
    let mut holidays = Holidays::default();

    // PowerShell 5.1 writes UTF-8 with a BOM; it is not part of the first key.
    for (index, raw_line) in content.trim_start_matches('\u{feff}').lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("{}:{line_number}: expected key=value", path.display()))?;
        let key = key.trim();
        let value = value.trim();
        match key {
            "width" => width = Some(parse_dimension(value, "width", path, line_number)?),
            "height" => height = Some(parse_dimension(value, "height", path, line_number)?),
            "wallpaper_mode" => {
                wallpaper_mode = match value {
                    "per-monitor" => WallpaperMode::PerMonitor,
                    "single" => WallpaperMode::Single,
                    _ => {
                        return Err(format!(
                            "{}:{line_number}: wallpaper_mode must be per-monitor or single",
                            path.display()
                        )
                        .into())
                    }
                }
            }
            "holidays" => {
                holidays.national = match value {
                    "japan" => true,
                    "none" => false,
                    _ => {
                        return Err(format!(
                            "{}:{line_number}: holidays must be japan or none",
                            path.display()
                        )
                        .into())
                    }
                }
            }
            "holiday" => {
                let (date, name) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
                let date = CalendarDate::parse(date).map_err(|error| {
                    format!(
                        "{}:{line_number}: holiday must be a date such as 2026-12-29 and a name: {error}",
                        path.display()
                    )
                })?;
                let name = name.trim();
                if name.chars().count() > 40 || name.chars().any(char::is_control) {
                    return Err(format!(
                        "{}:{line_number}: a holiday name may have up to 40 printable characters",
                        path.display()
                    )
                    .into());
                }
                holidays.own.push((date, name.to_owned()));
            }
            key if REMOVED_KEYS.contains(&key) => {
                return Err(format!(
                    "{}:{line_number}: '{key}' is no longer used; remove this line",
                    path.display()
                )
                .into())
            }
            _ => {
                return Err(format!("{}:{line_number}: unknown key '{key}'", path.display()).into())
            }
        }
    }

    Ok(Config {
        width: width.ok_or("missing setting 'width'")?,
        height: height.ok_or("missing setting 'height'")?,
        wallpaper_mode,
        holidays,
    })
}

/// Whether a monitor of this size can be rendered (same limits as the ini).
pub fn fits_render_limits(width: u32, height: u32) -> bool {
    (1..=MAX_WIDTH).contains(&width) && (1..=MAX_HEIGHT).contains(&height)
}

fn parse_dimension(value: &str, name: &str, path: &Path, line: usize) -> AppResult<u32> {
    let dimension: u32 = value
        .parse()
        .map_err(|_| format!("{}:{line}: {name} must be an integer", path.display()))?;
    let maximum = if name == "width" {
        MAX_WIDTH
    } else {
        MAX_HEIGHT
    };
    if dimension == 0 || dimension > maximum {
        return Err(format!(
            "{}:{line}: {name} must be between 1 and {maximum}",
            path.display()
        )
        .into());
    }
    Ok(dimension)
}

#[cfg(test)]
mod tests {
    use super::read_config;
    use crate::calendar::CalendarDate;
    use std::fs;

    fn config_with(lines: &str) -> Result<super::Config, String> {
        let path = std::env::temp_dir().join(format!(
            "wallpaper-dashboard-config-{}-{}.ini",
            std::process::id(),
            lines.len()
        ));
        fs::write(&path, format!("\u{feff}width=100\nheight=100\n{lines}")).unwrap();
        let result = read_config(&path).map_err(|error| error.to_string());
        let _ = fs::remove_file(&path);
        result
    }

    #[test]
    fn holidays_can_be_turned_off_and_added() {
        let config = config_with("").unwrap();
        assert!(config.holidays.national);
        assert!(config.holidays.own.is_empty());
        let config =
            config_with("holidays=none\nholiday=2026-12-29 年末休み\nholiday=2026-12-30\n")
                .unwrap();
        assert!(!config.holidays.national);
        let day = |day| CalendarDate {
            year: 2026,
            month: 12,
            day,
        };
        assert_eq!(config.holidays.name(day(29)), Some("年末休み"));
        assert_eq!(config.holidays.name(day(30)), Some(""));
        assert!(config_with("holidays=us\n")
            .unwrap_err()
            .contains("japan or none"));
        assert!(config_with("holiday=12/29 休み\n")
            .unwrap_err()
            .contains("2026-12-29"));
    }
}
