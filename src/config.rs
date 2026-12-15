use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;
const CONFIG_TEMPLATE: &str = "# Wallpaper Dashboard settings (ASCII text for the first version)\n\
width=1920\n\
height=1080\n\
title=My Dashboard\n\
subtitle=Your desktop at a glance\n\
status=Everything is ready\n\
accent=#55C2A3\n";
const MAX_WIDTH: u32 = 7680;
const MAX_HEIGHT: u32 = 4320;

#[derive(Debug)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub subtitle: String,
    pub status: String,
    pub accent: [u8; 3],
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
    let mut title = None;
    let mut subtitle = None;
    let mut status = None;
    let mut accent = None;

    for (index, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') && !line.contains('=') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("{}:{}: expected key=value", path.display(), index + 1))?;
        let key = key.trim();
        let value = value.trim();
        match key {
            "width" => width = Some(parse_dimension(value, "width", path, index + 1)?),
            "height" => height = Some(parse_dimension(value, "height", path, index + 1)?),
            "title" => title = Some(value.to_owned()),
            "subtitle" => subtitle = Some(value.to_owned()),
            "status" => status = Some(value.to_owned()),
            "accent" => {
                accent =
                    Some(parse_color(value).map_err(|message| {
                        format!("{}:{}: {message}", path.display(), index + 1)
                    })?)
            }
            _ => {
                return Err(format!("{}:{}: unknown key '{key}'", path.display(), index + 1).into())
            }
        }
    }

    Ok(Config {
        width: width.ok_or("missing setting 'width'")?,
        height: height.ok_or("missing setting 'height'")?,
        title: title.ok_or("missing setting 'title'")?,
        subtitle: subtitle.ok_or("missing setting 'subtitle'")?,
        status: status.ok_or("missing setting 'status'")?,
        accent: accent.ok_or("missing setting 'accent'")?,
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

fn parse_color(value: &str) -> Result<[u8; 3], String> {
    let digits = value
        .strip_prefix('#')
        .ok_or("accent must use #RRGGBB format")?;
    if digits.len() != 6 {
        return Err("accent must use #RRGGBB format".to_owned());
    }
    let channel = |range| {
        u8::from_str_radix(&digits[range], 16)
            .map_err(|_| "accent must use #RRGGBB format".to_owned())
    };
    Ok([channel(0..2)?, channel(2..4)?, channel(4..6)?])
}
