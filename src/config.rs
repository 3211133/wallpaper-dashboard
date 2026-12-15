use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;
const CONFIG_TEMPLATE: &str = "# Wallpaper Dashboard output size in pixels\n\
width=1920\n\
height=1080\n";
/// Keys that only the removed JSON v1 panel used.
const REMOVED_KEYS: [&str; 4] = ["title", "subtitle", "status", "accent"];
const MAX_WIDTH: u32 = 7680;
const MAX_HEIGHT: u32 = 4320;

#[derive(Debug)]
pub struct Config {
    pub width: u32,
    pub height: u32,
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

    for (index, raw_line) in content.lines().enumerate() {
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
            key if REMOVED_KEYS.contains(&key) => {
                return Err(format!(
                    "{}:{line_number}: '{key}' is no longer used; remove this line",
                    path.display()
                )
                .into())
            }
            _ => {
                return Err(
                    format!("{}:{line_number}: unknown key '{key}'", path.display()).into(),
                )
            }
        }
    }

    Ok(Config {
        width: width.ok_or("missing setting 'width'")?,
        height: height.ok_or("missing setting 'height'")?,
    })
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
