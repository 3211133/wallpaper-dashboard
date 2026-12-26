use super::render::RenderInputs;
use crate::platform::wallpaper::plain_path;
use std::error::Error;
use std::fs;
use std::time::UNIX_EPOCH;

type AppResult<T> = Result<T, Box<dyn Error>>;
// Bump this when the same render model can produce different pixels.
const RENDERER_FORMAT_VERSION: &str = "21";
const UPDATE_STATE_FORMAT: &str = "v3";

/// `monitor` names the display the image is for, so moving an image to
/// another monitor (or a monitor change) re-renders it.
pub(super) fn update_fingerprint(inputs: &RenderInputs, monitor: Option<&str>) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    hash_optional_field(&mut hash, b"monitor", monitor);
    hash_field(
        &mut hash,
        b"package-version",
        env!("CARGO_PKG_VERSION").as_bytes(),
    );
    hash_field(
        &mut hash,
        b"renderer-format",
        RENDERER_FORMAT_VERSION.as_bytes(),
    );
    hash_field(
        &mut hash,
        b"compiled-layout",
        inputs.layout_fingerprint.as_bytes(),
    );
    hash_field(&mut hash, b"width", &inputs.config.width.to_le_bytes());
    hash_field(&mut hash, b"height", &inputs.config.height.to_le_bytes());
    // Holidays come from dashboard.ini, not the layout.
    hash_field(
        &mut hash,
        b"national-holidays",
        &[u8::from(inputs.config.holidays.national)],
    );
    for (date, name) in &inputs.config.holidays.own {
        hash_field(&mut hash, b"own-holiday", date.iso_label().as_bytes());
        hash_field(&mut hash, b"own-holiday-name", name.as_bytes());
    }
    hash_field(&mut hash, b"clock-year", &inputs.clock.year.to_le_bytes());
    hash_field(&mut hash, b"clock-month", &inputs.clock.month.to_le_bytes());
    hash_field(&mut hash, b"clock-day", &inputs.clock.day.to_le_bytes());
    hash_field(&mut hash, b"clock-hour", &inputs.clock.hour.to_le_bytes());
    hash_field(
        &mut hash,
        b"clock-minute",
        &inputs.clock.minute.to_le_bytes(),
    );

    hash_field(
        &mut hash,
        b"bluetooth-battery-count",
        &inputs.bluetooth_batteries.len().to_le_bytes(),
    );
    for battery in &inputs.bluetooth_batteries {
        hash_field(
            &mut hash,
            b"bluetooth-battery-name",
            battery.name.as_bytes(),
        );
        hash_field(&mut hash, b"bluetooth-battery-percent", &[battery.percent]);
        hash_field(
            &mut hash,
            b"bluetooth-battery-kind",
            battery.kind.key().as_bytes(),
        );
    }

    let stats = &inputs.system_stats;
    hash_field(&mut hash, b"system-cpu", &[stats.cpu_percent]);
    hash_field(&mut hash, b"system-memory", &[stats.memory_percent]);
    for disk in &stats.disks {
        hash_field(
            &mut hash,
            b"system-disk",
            format!("{}:{}", disk.letter, disk.free_bytes >> 30).as_bytes(),
        );
    }
    hash_field(
        &mut hash,
        b"system-uptime-minutes",
        &(stats.uptime_seconds / 60).to_le_bytes(),
    );

    match inputs.data.as_ref() {
        Some(calendar) => {
            hash_field(&mut hash, b"data-mode", b"calendar-v2");
            hash_field(&mut hash, b"calendar-stale", &[u8::from(calendar.stale)]);
            hash_field(
                &mut hash,
                b"calendar-day-count",
                &calendar.days.len().to_le_bytes(),
            );
            for (index, day) in calendar.days.iter().enumerate() {
                hash_field(&mut hash, b"calendar-day-index", &index.to_le_bytes());
                hash_field(&mut hash, b"calendar-date", day.date.iso_label().as_bytes());
                hash_optional_field(&mut hash, b"calendar-weather", day.weather.as_deref());
                hash_field(
                    &mut hash,
                    b"calendar-event-count",
                    &day.events.len().to_le_bytes(),
                );
                for (event_index, event) in day.events.iter().enumerate() {
                    hash_field(
                        &mut hash,
                        b"calendar-event-index",
                        &event_index.to_le_bytes(),
                    );
                    hash_field(&mut hash, b"calendar-event", event.as_bytes());
                }
            }
            hash_field(
                &mut hash,
                b"calendar-news-count",
                &calendar.news.len().to_le_bytes(),
            );
            for (index, headline) in calendar.news.iter().enumerate() {
                hash_field(&mut hash, b"calendar-news-index", &index.to_le_bytes());
                hash_field(&mut hash, b"calendar-news", headline.as_bytes());
            }
            hash_optional_field(
                &mut hash,
                b"weather-attribution",
                calendar.weather_attribution.as_deref(),
            );
        }
        None => hash_field(&mut hash, b"data-mode", b"none"),
    }

    format!("{hash:016x}")
}

fn hash_optional_field(hash: &mut u64, label: &[u8], value: Option<&str>) {
    match value {
        Some(value) => {
            hash_field(hash, label, b"some");
            hash_field(hash, label, value.as_bytes());
        }
        None => hash_field(hash, label, b"none"),
    }
}

fn hash_field(hash: &mut u64, label: &[u8], value: &[u8]) {
    for byte in label
        .iter()
        .copied()
        .chain([0])
        .chain(value.iter().copied())
        .chain([0xff])
    {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

/// True when the state file matches `fingerprint` and the file on disk, and
/// Windows (as `current` reports it) still shows this file.
pub(super) fn update_is_current(
    output_path: &std::path::Path,
    fingerprint: &str,
    current: impl FnOnce() -> AppResult<std::path::PathBuf>,
) -> AppResult<bool> {
    let output_path = match fs::canonicalize(output_path) {
        Ok(path) => path,
        Err(_) => return Ok(false),
    };
    let metadata = match fs::metadata(&output_path) {
        Ok(metadata) => metadata,
        Err(_) => return Ok(false),
    };
    let state = match fs::read_to_string(update_state_path(&output_path)) {
        Ok(state) => state,
        Err(_) => return Ok(false),
    };
    let expected_length = metadata.len().to_string();
    let expected_modified = file_modified_nanos(&metadata).to_string();
    let mut fields = state.lines();
    if fields.next() != Some(UPDATE_STATE_FORMAT)
        || fields.next() != Some(fingerprint)
        || fields.next() != Some(expected_length.as_str())
        || fields.next() != Some(expected_modified.as_str())
    {
        return Ok(false);
    }

    let current_path = match current() {
        Ok(path) => path,
        Err(_) => return Ok(false),
    };
    Ok(plain_path(&current_path)
        .to_string_lossy()
        .eq_ignore_ascii_case(&plain_path(&output_path).to_string_lossy()))
}

pub(super) fn write_update_state(
    output_path: &std::path::Path,
    fingerprint: &str,
) -> AppResult<()> {
    let output_path = fs::canonicalize(output_path)?;
    let metadata = fs::metadata(&output_path)?;
    let state = format!(
        "{UPDATE_STATE_FORMAT}\n{fingerprint}\n{}\n{}\n",
        metadata.len(),
        file_modified_nanos(&metadata)
    );
    fs::write(update_state_path(&output_path), state)?;
    Ok(())
}

fn update_state_path(output_path: &std::path::Path) -> std::path::PathBuf {
    let file_name = output_path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| "wallpaper.png".into());
    output_path.with_file_name(format!("{file_name}.state"))
}

fn file_modified_nanos(metadata: &fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
mod bluetooth_battery_fingerprint_tests {
    use super::{update_fingerprint, RenderInputs};
    use crate::clock::LocalDateTime;
    use crate::config::read_config;
    use crate::layout::compiled;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use std::path::Path;

    fn inputs(device_name: &str, percent: u8) -> RenderInputs {
        let config = read_config(Path::new("dashboard.ini")).expect("read config fixture");
        let (layout, layout_fingerprint) =
            compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml"))
                .expect("read layout fixture");
        RenderInputs {
            config,
            data: None,
            bluetooth_batteries: vec![BluetoothBattery {
                name: device_name.to_owned(),
                percent,
                kind: crate::devices::DeviceKind::Headphones,
            }],
            system_stats: Default::default(),
            clock: LocalDateTime {
                year: 2026,
                month: 12,
                day: 15,
                hour: 12,
                minute: 0,
            },
            layout,
            layout_fingerprint,
            static_cache: None,
        }
    }

    #[test]
    fn state_file_sits_next_to_the_output() {
        assert_eq!(
            super::update_state_path(Path::new("out/wallpaper.png")),
            Path::new("out/wallpaper.png.state")
        );
    }

    #[test]
    fn a_missing_or_stale_state_file_means_not_current() {
        let directory =
            std::env::temp_dir().join(format!("wallpaper-dashboard-state-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let output = directory.join("wallpaper.png");
        std::fs::write(&output, b"png").unwrap();
        assert!(!super::update_is_current(&output, "abc", || Ok(output.clone())).unwrap());
        super::write_update_state(&output, "abc").unwrap();
        let on_screen = || Ok(std::fs::canonicalize(&output).unwrap());
        assert!(super::update_is_current(&output, "abc", on_screen).unwrap());
        assert!(!super::update_is_current(&output, "abd", on_screen).unwrap());
        let elsewhere = || Ok(directory.join("other.png"));
        assert!(!super::update_is_current(&output, "abc", elsewhere).unwrap());
        let state = std::fs::read_to_string(super::update_state_path(&output)).unwrap();
        assert!(state.starts_with("v3\nabc\n3\n"));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn another_monitor_or_resolution_invalidates_update_fingerprint() {
        let mut inputs = inputs("ヘッドホン", 75);
        let first = update_fingerprint(&inputs, Some("monitor-a"));
        assert_ne!(first, update_fingerprint(&inputs, Some("monitor-b")));
        assert_ne!(first, update_fingerprint(&inputs, None));
        inputs.config.width = 3840;
        inputs.config.height = 2160;
        assert_ne!(first, update_fingerprint(&inputs, Some("monitor-a")));
    }

    #[test]
    fn battery_percentage_change_invalidates_update_fingerprint() {
        assert_ne!(
            update_fingerprint(&inputs("ヘッドホン", 75), None),
            update_fingerprint(&inputs("ヘッドホン", 76), None)
        );
    }

    #[test]
    fn battery_device_name_change_invalidates_update_fingerprint() {
        assert_ne!(
            update_fingerprint(&inputs("ヘッドホン", 75), None),
            update_fingerprint(&inputs("キーボード", 75), None)
        );
    }
}
