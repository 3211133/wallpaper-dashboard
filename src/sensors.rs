//! Bluetooth battery levels and PC load, measured at most every few minutes.
//!
//! Measuring takes time (the Bluetooth device query), while the clock still
//! needs a redraw every minute. So the last measurement is kept in a small
//! text file and reused until it is older than `MAX_AGE_SECONDS`. Uptime is
//! stored as the boot time, so it keeps advancing between measurements.
//! The file also keeps Windows' CPU time counters: the next measurement
//! compares against them, so the CPU load is the average over those few
//! minutes and nobody waits for a sample.
//! Only what the layout shows is measured: nothing at all when it shows no
//! PC value and no battery. The cache keeps which values it holds, so a
//! changed layout measures again.

use crate::devices::{DeviceKind, DeviceRule};
use crate::layout::needs::Needs;
use crate::platform::bluetooth_battery::{read_connected_batteries, BluetoothBattery};
use crate::platform::system_stats::{read_system_stats, CpuTimes, DiskSpace, SystemStats};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_CACHE_FILE: &str = "data/sensors-cache.txt";
pub const MAX_AGE_SECONDS: u64 = 300;
/// Counters older than this are not compared against: after hours without
/// updates (logged off, asleep) the average would hide the current load.
const MAX_CPU_GAP_SECONDS: u64 = 3 * MAX_AGE_SECONDS;
const FORMAT: &str = "sensors-v2";

pub struct Sensors {
    pub batteries: Vec<BluetoothBattery>,
    pub stats: SystemStats,
    /// False when the values came from the cache file, or nothing is needed.
    pub measured: bool,
}

/// What `needs` asks for: cached values if they are recent enough and were
/// measured for the same needs, otherwise a new measurement (which is then
/// saved; a failed save only means measuring again next time). With nothing
/// needed, nothing is measured, read or written.
pub fn read_sensors(rules: &[DeviceRule], cache_path: &Path, needs: &Needs) -> Sensors {
    if !needs.sensors() {
        return Sensors {
            batteries: Vec::new(),
            stats: SystemStats::default(),
            measured: false,
        };
    }
    let key = needs.sensor_key();
    let now = unix_now();
    let cached = fs::read_to_string(cache_path)
        .ok()
        .and_then(|text| parse_cache(&text));
    let mut previous_cpu = None;
    if let Some(cached) = cached {
        if cached.needs == key
            && cached.measured_at <= now
            && now - cached.measured_at < MAX_AGE_SECONDS
        {
            let mut stats = cached.stats;
            stats.uptime_seconds = now.saturating_sub(cached.boot);
            return Sensors {
                batteries: cached.batteries,
                stats,
                measured: false,
            };
        }
        if cached.measured_at <= now && now - cached.measured_at <= MAX_CPU_GAP_SECONDS {
            previous_cpu = cached.cpu_times;
        }
    }
    let batteries = if needs.batteries {
        read_connected_batteries(rules)
    } else {
        Vec::new()
    };
    let (stats, cpu_times) = read_system_stats(previous_cpu, needs);
    let text = format_cache(now, &key, &batteries, &stats, cpu_times);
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

fn format_cache(
    now: u64,
    needs: &str,
    batteries: &[BluetoothBattery],
    stats: &SystemStats,
    cpu_times: Option<CpuTimes>,
) -> String {
    let mut text = format!(
        "{FORMAT}\nmeasured {now}\nneeds {needs}\ncpu {}\nmemory {}\nboot {}\n",
        stats.cpu_percent,
        stats.memory_percent,
        now.saturating_sub(stats.uptime_seconds)
    );
    if let Some(times) = cpu_times {
        text += &format!("cpu-times {} {} {}\n", times.idle, times.total, times.boot);
    }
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

struct Cached {
    measured_at: u64,
    /// `Needs::sensor_key` of the layout it was measured for.
    needs: String,
    batteries: Vec<BluetoothBattery>,
    /// Without uptime: that comes from `boot`.
    stats: SystemStats,
    boot: u64,
    cpu_times: Option<CpuTimes>,
}

/// Anything unexpected makes the whole cache invalid, so it is measured
/// again.
fn parse_cache(text: &str) -> Option<Cached> {
    let mut lines = text.lines();
    if lines.next()? != FORMAT {
        return None;
    }
    let (mut measured, mut needs, mut boot, mut cpu_times) = (None, None, None, None);
    let mut stats = SystemStats::default();
    let mut batteries = Vec::new();
    for line in lines {
        let (key, rest) = line.split_once(' ')?;
        match key {
            "measured" => measured = Some(rest.parse().ok()?),
            "needs" => needs = Some(rest.to_owned()),
            "boot" => boot = Some(rest.parse().ok()?),
            "cpu" => stats.cpu_percent = rest.parse().ok().filter(|value| *value <= 100)?,
            "memory" => stats.memory_percent = rest.parse().ok().filter(|value| *value <= 100)?,
            "cpu-times" => {
                let mut parts = rest.split(' ');
                cpu_times = Some(CpuTimes {
                    idle: parts.next()?.parse().ok()?,
                    total: parts.next()?.parse().ok()?,
                    boot: parts.next()?.parse().ok()?,
                });
            }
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
    Some(Cached {
        measured_at: measured?,
        needs: needs?,
        batteries,
        stats,
        boot: boot?,
        cpu_times,
    })
}

#[cfg(test)]
mod tests {
    use super::{format_cache, parse_cache};
    use crate::devices::DeviceKind;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use crate::platform::system_stats::{cpu_percent_between, CpuTimes};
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
        let times = CpuTimes {
            idle: 7_000,
            total: 9_000,
            boot: 6_400,
        };
        let text = format_cache(10_000, "cpu batteries", &batteries, &stats, Some(times));
        let parsed = parse_cache(&text).unwrap();
        assert_eq!(parsed.measured_at, 10_000);
        assert_eq!(parsed.needs, "cpu batteries");
        assert_eq!(parsed.boot, 6_400);
        assert_eq!(parsed.batteries, batteries);
        assert_eq!(parsed.stats.disks, stats.disks);
        assert_eq!(parsed.stats.cpu_percent, 15);
        assert_eq!(parsed.cpu_times, Some(times));
        // A file written before the counters were kept is still read.
        let old = format_cache(10_000, "cpu", &batteries, &stats, None);
        assert_eq!(parse_cache(&old).unwrap().cpu_times, None);
        assert!(parse_cache(&text.replace("cpu-times 7000", "cpu-times x")).is_none());
        assert!(parse_cache("sensors-v0\nmeasured 1\nboot 0\n").is_none());
        // A file from before the needs were kept is measured again.
        assert!(parse_cache("sensors-v1\nmeasured 1\nboot 0\n").is_none());
        assert!(parse_cache(&text.replace("needs cpu batteries\n", "")).is_none());
        assert!(parse_cache(&text.replace("cpu 15", "cpu 150")).is_none());
        assert!(parse_cache(&text.replace("headphones", "toaster")).is_none());
    }

    #[test]
    fn cpu_load_comes_from_the_previous_counters() {
        let before = CpuTimes {
            idle: 1_000,
            total: 2_000,
            boot: 500,
        };
        // 1000 units passed, 250 of them idle: 75% busy.
        let after = CpuTimes {
            idle: 1_250,
            total: 3_000,
            boot: 501,
        };
        assert_eq!(cpu_percent_between(before, after), Some(75));
        // Another boot, or no time passed: sample instead.
        assert_eq!(
            cpu_percent_between(
                before,
                CpuTimes {
                    boot: 9_000,
                    ..after
                }
            ),
            None
        );
        assert_eq!(cpu_percent_between(before, before), None);
        // Counters that went backwards.
        assert_eq!(
            cpu_percent_between(before, CpuTimes { idle: 900, ..after }),
            None
        );
    }
}
