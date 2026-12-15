use crate::layout::{
    color_string, format_percent, parse_color, parse_percent, CalendarLayout, ClockLayout,
    HeaderLayout, Layout, NewsLayout, Region,
};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type AppResult<T> = Result<T, Box<dyn Error>>;
const IR_FORMAT: &str = "wallpaper-dashboard-layout";
pub const IR_VERSION: &str = "2";
const MAX_IR_BYTES: u64 = 65_536;

pub fn read_file(path: &Path) -> AppResult<(Layout, String)> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("cannot read compiled layout {}: {error}", path.display()))?;
    if metadata.len() > MAX_IR_BYTES {
        return Err(format!("compiled layout {} is too large", path.display()).into());
    }
    let content = fs::read_to_string(path)
        .map_err(|error| format!("cannot read compiled layout {}: {error}", path.display()))?;
    let layout = parse_ir(&content).map_err(|message| format!("{}: {message}", path.display()))?;
    Ok((layout, fingerprint(content.as_bytes())))
}

pub fn write_file(path: &Path, layout: &Layout) -> AppResult<()> {
    layout.validate()?;
    let content = encode_ir(layout);
    let temporary = sibling_path(path, "tmp");
    let backup = sibling_path(path, "bak");

    if !path.exists() && backup.exists() {
        fs::rename(&backup, path).map_err(|error| {
            format!(
                "cannot restore previous compiled layout {}: {error}",
                path.display()
            )
        })?;
    }
    if temporary.exists() {
        fs::remove_file(&temporary)?;
    }
    fs::write(&temporary, content.as_bytes()).map_err(|error| {
        format!(
            "cannot write temporary compiled layout {}: {error}",
            temporary.display()
        )
    })?;

    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        if let Err(error) = fs::rename(path, &backup) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "cannot preserve existing layout {}: {error}",
                path.display()
            )
            .into());
        }
    }
    if let Err(error) = fs::rename(&temporary, path) {
        if backup.exists() {
            let _ = fs::rename(&backup, path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "cannot finalize compiled layout {}: {error}",
            path.display()
        )
        .into());
    }
    if backup.exists() {
        fs::remove_file(&backup)?;
    }
    Ok(())
}

fn encode_ir(layout: &Layout) -> String {
    let mut lines = vec![
        format!("format={IR_FORMAT}"),
        format!("version={IR_VERSION}"),
        format!("color.background={}", color_string(layout.background)),
        format!("color.panel={}", color_string(layout.panel)),
        format!("color.accent={}", color_string(layout.accent)),
        format!("color.text={}", color_string(layout.text)),
        format!("color.muted={}", color_string(layout.muted)),
        format!("header.region={}", encode_region(&layout.header.region)),
        format!(
            "header.title_size={}",
            format_percent(layout.header.title_size)
        ),
        format!(
            "header.subtitle_size={}",
            format_percent(layout.header.subtitle_size)
        ),
        format!("clock.region={}", encode_region(&layout.clock.region)),
        format!("clock.date_size={}", format_percent(layout.clock.date_size)),
        format!("clock.time_size={}", format_percent(layout.clock.time_size)),
        format!("calendar.region={}", encode_region(&layout.calendar.region)),
        format!(
            "calendar.current_week_share={}",
            format_percent(layout.calendar.current_week_share)
        ),
        format!(
            "calendar.future_week_share={}",
            format_percent(layout.calendar.future_week_share)
        ),
        format!(
            "calendar.week_title_size_current={}",
            format_percent(layout.calendar.week_title_size_current)
        ),
        format!(
            "calendar.week_title_size_future={}",
            format_percent(layout.calendar.week_title_size_future)
        ),
        format!(
            "calendar.date_size_current={}",
            format_percent(layout.calendar.date_size_current)
        ),
        format!(
            "calendar.date_size_future={}",
            format_percent(layout.calendar.date_size_future)
        ),
        format!(
            "calendar.detail_size_current={}",
            format_percent(layout.calendar.detail_size_current)
        ),
        format!(
            "calendar.detail_size_future={}",
            format_percent(layout.calendar.detail_size_future)
        ),
        format!("news.region={}", encode_region(&layout.news.region)),
        format!("news.title={}", escape_ir(&layout.news.title)),
        format!("news.font_size={}", format_percent(layout.news.font_size)),
        format!("news.max_items={}", layout.news.max_items),
    ];
    lines.push(String::new());
    lines.join("\n")
}

fn parse_ir(content: &str) -> Result<Layout, String> {
    let mut fields = BTreeMap::new();
    for (index, line) in content.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let line_number = index + 1;
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("{line_number}: expected key=value"));
        };
        if fields
            .insert(key.to_owned(), (value.to_owned(), line_number))
            .is_some()
        {
            return Err(format!("{line_number}: duplicate key '{key}'"));
        }
    }
    let known = [
        "format",
        "version",
        "color.background",
        "color.panel",
        "color.accent",
        "color.text",
        "color.muted",
        "header.region",
        "header.title_size",
        "header.subtitle_size",
        "clock.region",
        "clock.date_size",
        "clock.time_size",
        "calendar.region",
        "calendar.current_week_share",
        "calendar.future_week_share",
        "calendar.week_title_size_current",
        "calendar.week_title_size_future",
        "calendar.date_size_current",
        "calendar.date_size_future",
        "calendar.detail_size_current",
        "calendar.detail_size_future",
        "news.region",
        "news.title",
        "news.font_size",
        "news.max_items",
    ];
    for (key, (_, line)) in &fields {
        if !known.contains(&key.as_str()) {
            return Err(format!("{line}: unknown key '{key}'"));
        }
    }

    let format = take(&mut fields, "format")?;
    if format.0 != IR_FORMAT {
        return Err(format!("{}: unsupported format", format.1));
    }
    let version = take(&mut fields, "version")?;
    if version.0 != IR_VERSION {
        return Err(format!("{}: unsupported version", version.1));
    }
    let layout = Layout {
        background: parse_color(&take(&mut fields, "color.background")?.0)?,
        panel: parse_color(&take(&mut fields, "color.panel")?.0)?,
        accent: parse_color(&take(&mut fields, "color.accent")?.0)?,
        text: parse_color(&take(&mut fields, "color.text")?.0)?,
        muted: parse_color(&take(&mut fields, "color.muted")?.0)?,
        header: HeaderLayout {
            region: parse_region(&take(&mut fields, "header.region")?.0)?,
            title_size: parse_percent(&take(&mut fields, "header.title_size")?.0)?,
            subtitle_size: parse_percent(&take(&mut fields, "header.subtitle_size")?.0)?,
        },
        clock: ClockLayout {
            region: parse_region(&take(&mut fields, "clock.region")?.0)?,
            date_size: parse_percent(&take(&mut fields, "clock.date_size")?.0)?,
            time_size: parse_percent(&take(&mut fields, "clock.time_size")?.0)?,
        },
        calendar: CalendarLayout {
            region: parse_region(&take(&mut fields, "calendar.region")?.0)?,
            current_week_share: parse_percent(
                &take(&mut fields, "calendar.current_week_share")?.0,
            )?,
            future_week_share: parse_percent(&take(&mut fields, "calendar.future_week_share")?.0)?,
            week_title_size_current: parse_percent(
                &take(&mut fields, "calendar.week_title_size_current")?.0,
            )?,
            week_title_size_future: parse_percent(
                &take(&mut fields, "calendar.week_title_size_future")?.0,
            )?,
            date_size_current: parse_percent(&take(&mut fields, "calendar.date_size_current")?.0)?,
            date_size_future: parse_percent(&take(&mut fields, "calendar.date_size_future")?.0)?,
            detail_size_current: parse_percent(
                &take(&mut fields, "calendar.detail_size_current")?.0,
            )?,
            detail_size_future: parse_percent(
                &take(&mut fields, "calendar.detail_size_future")?.0,
            )?,
        },
        news: NewsLayout {
            region: parse_region(&take(&mut fields, "news.region")?.0)?,
            title: unescape_ir(&take(&mut fields, "news.title")?.0)?,
            font_size: parse_percent(&take(&mut fields, "news.font_size")?.0)?,
            max_items: take(&mut fields, "news.max_items")?
                .0
                .parse()
                .map_err(|_| "news.max_items must be an integer".to_owned())?,
        },
    };
    if !fields.is_empty() {
        return Err("unexpected unconsumed IR fields".into());
    }
    layout.validate()?;
    Ok(layout)
}

fn take(
    fields: &mut BTreeMap<String, (String, usize)>,
    key: &str,
) -> Result<(String, usize), String> {
    fields
        .remove(key)
        .ok_or_else(|| format!("missing required key '{key}'"))
}

fn encode_region(region: &Region) -> String {
    format!(
        "{},{},{},{}",
        format_percent(region.x),
        format_percent(region.y),
        format_percent(region.width),
        format_percent(region.height)
    )
}

fn parse_region(value: &str) -> Result<Region, String> {
    let values: Vec<_> = value.split(',').collect();
    if values.len() != 4 {
        return Err("region must contain x,y,width,height".into());
    }
    Ok(Region {
        x: parse_percent(values[0])?,
        y: parse_percent(values[1])?,
        width: parse_percent(values[2])?,
        height: parse_percent(values[3])?,
    })
}

fn escape_ir(value: &str) -> String {
    value.replace('\\', "\\\\").replace('=', "\\=")
}

fn unescape_ir(value: &str) -> Result<String, String> {
    let mut output = String::new();
    let mut escaped = false;
    for character in value.chars() {
        if escaped {
            if !matches!(character, '\\' | '=') {
                return Err("unsupported IR escape".into());
            }
            output.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else {
            output.push(character);
        }
    }
    if escaped {
        return Err("unterminated IR escape".into());
    }
    Ok(output)
}

fn fingerprint(content: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in content {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn sibling_path(path: &Path, suffix: &str) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| "layout.ir".into());
    path.with_file_name(format!("{name}.{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::{encode_ir, parse_ir};
    use crate::layout_source::parse_source;

    #[test]
    fn compiled_layout_round_trips_through_readable_ir() {
        let layout = parse_source(include_str!("../layouts/calendar-dashboard.xml"))
            .expect("bundled layout is valid");
        let encoded = encode_ir(&layout);
        let decoded = parse_ir(&encoded).expect("generated IR is valid");
        assert_eq!(decoded, layout);
    }

    #[test]
    fn unsupported_ir_keys_are_rejected() {
        let layout = parse_source(include_str!("../layouts/calendar-dashboard.xml"))
            .expect("bundled layout is valid");
        let encoded = format!("{}unexpected=value\n", encode_ir(&layout));
        assert!(parse_ir(&encoded)
            .expect_err("unknown key must fail")
            .contains("unknown key 'unexpected'"));
    }
}
