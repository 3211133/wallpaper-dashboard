//! Bluetooth battery levels and PC load, measured at most every few minutes.
//!
//! Measuring takes most of an update's time (a 0.25 s CPU sample and the
//! Bluetooth device query), while the clock still needs a redraw every
//! minute. So the last measurement is kept in a small text file and reused
//! until it is older than `MAX_AGE_SECONDS`. Uptime is stored as the boot
//! time, so it keeps advancing between measurements.

use crate::devices::{DeviceKind, DeviceRule};
use crate::platform::bluetooth_battery::{read_connected_batteries, BluetoothBattery};
use crate::platform::system_stats::{read_system_stats, DiskSpace, SystemStats};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_CACHE_FILE: &str = "data/sensors-cache.txt";
pub const MAX_AGE_SECONDS: u64 = 300;
const FORMAT: &str = "sensors-v1";

pub struct Sensors {
    pub batteries: Vec<BluetoothBattery>,
    pub stats: SystemStats,
    /// False when the values came from the cache file.
    pub measured: bool,
}

/// Cached values if they are recent enough, otherwise a new measurement
/// (which is then saved; a failed save only means measuring again next time).
pub fn read_sensors(rules: &[DeviceRule], cache_path: &Path) -> Sensors {
    let now = unix_now();
    if let Some((measured_at, batteries, mut stats, boot)) = fs::read_to_string(cache_path)
        .ok()
        .and_then(|text| parse_cache(&text))
    {
        if measured_at <= now && now - measured_at < MAX_AGE_SECONDS {
            stats.uptime_seconds = now.saturating_sub(boot);
            return Sensors {
                batteries,
                stats,
                measured: false,
            };
        }
    }
    let batteries = read_connected_batteries(rules);
    let stats = read_system_stats();
    let text = format_cache(now, &batteries, &stats);
    if let Some(parent) = cache_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(cache_path, text);
    Sensors {
        batteries,
        stats,
        measured: true,
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn format_cache(now: u64, batteries: &[BluetoothBattery], stats: &SystemStats) -> String {
    let mut text = format!(
        "{FORMAT}\nmeasured {now}\ncpu {}\nmemory {}\nboot {}\n",
        stats.cpu_percent,
        stats.memory_percent,
        now.saturating_sub(stats.uptime_seconds)
    );
    for disk in &stats.disks {
        text += &format!(
            "disk {} {} {}\n",
            disk.letter, disk.free_bytes, disk.total_bytes
        );
    }
    for battery in batteries {
        // The name goes last: it may contain spaces.
        let name: String = battery
            .name
            .chars()
            .map(|character| {
                if character.is_control() {
                    ' '
                } else {
                    character
                }
            })
            .collect();
        text += &format!(
            "battery {} {} {name}\n",
            battery.kind.key(),
            battery.percent
        );
    }
    text
}

/// (measured at, batteries, stats without uptime, boot time). Anything
/// unexpected makes the whole cache invalid, so it is measured again.
fn parse_cache(text: &str) -> Option<(u64, Vec<BluetoothBattery>, SystemStats, u64)> {
    let mut lines = text.lines();
    if lines.next()? != FORMAT {
        return None;
    }
    let (mut measured, mut boot) = (None, None);
    let mut stats = SystemStats::default();
    let mut batteries = Vec::new();
    for line in lines {
        let (key, rest) = line.split_once(' ')?;
        match key {
            "measured" => measured = Some(rest.parse().ok()?),
            "boot" => boot = Some(rest.parse().ok()?),
            "cpu" => stats.cpu_percent = rest.parse().ok().filter(|value| *value <= 100)?,
            "memory" => stats.memory_percent = rest.parse().ok().filter(|value| *value <= 100)?,
            "disk" => {
                let mut parts = rest.split(' ');
                let letter = parts.next()?.chars().next()?;
                let free_bytes = parts.next()?.parse().ok()?;
                let total_bytes = parts.next()?.parse().ok()?;
                stats.disks.push(DiskSpace {
                    letter,
                    free_bytes,
                    total_bytes,
                });
            }
            "battery" => {
                let mut parts = rest.splitn(3, ' ');
                let kind = DeviceKind::from_key(parts.next()?)?;
                let percent = parts.next()?.parse().ok().filter(|value| *value <= 100)?;
                batteries.push(BluetoothBattery {
                    name: parts.next().unwrap_or_default().to_owned(),
                    percent,
                    kind,
                });
            }
            _ => return None,
        }
    }
    Some((measured?, batteries, stats, boot?))
}

#[cfg(test)]
mod tests {
    use super::{format_cache, parse_cache};
    use crate::devices::DeviceKind;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use crate::platform::system_stats::{DiskSpace, SystemStats};

    #[test]
    fn cache_round_trips_and_rejects_garbage() {
        let batteries = vec![BluetoothBattery {
            name: "LE_ATH-M50xBT2 left".to_owned(),
            percent: 20,
            kind: DeviceKind::Headphones,
        }];
        let stats = SystemStats {
            cpu_percent: 15,
            memory_percent: 48,
            disks: vec![DiskSpace {
                letter: 'D',
                free_bytes: 750 << 30,
                total_bytes: 1_000 << 30,
            }],
            uptime_seconds: 3_600,
        };
        let text = format_cache(10_000, &batteries, &stats);
        let (measured, parsed_batteries, parsed_stats, boot) = parse_cache(&text).unwrap();
        assert_eq!(measured, 10_000);
        assert_eq!(boot, 6_400);
        assert_eq!(parsed_batteries, batteries);
        assert_eq!(parsed_stats.disks, stats.disks);
        assert_eq!(parsed_stats.cpu_percent, 15);
        assert!(parse_cache("sensors-v0\nmeasured 1\nboot 0\n").is_none());
        assert!(parse_cache(&text.replace("cpu 15", "cpu 150")).is_none());
        assert!(parse_cache(&text.replace("headphones", "toaster")).is_none());
    }
}
