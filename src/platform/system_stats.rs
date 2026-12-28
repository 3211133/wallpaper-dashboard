//! This PC's load and state: CPU, memory, fixed drives and uptime.

#[cfg(windows)]
use crate::layout::needs::Drives;
use crate::layout::needs::Needs;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemStats {
    /// Busy share of all cores since the previous measurement (a few
    /// minutes), or over a short sample when there is none, in percent.
    pub cpu_percent: u8,
    pub memory_percent: u8,
    /// Fixed (internal) drives in letter order: C:, D:, ...
    pub disks: Vec<DiskSpace>,
    pub uptime_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskSpace {
    pub letter: char,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

impl DiskSpace {
    pub fn used_percent(self) -> u8 {
        if self.total_bytes == 0 {
            return 0;
        }
        let used = self.total_bytes.saturating_sub(self.free_bytes);
        (used.saturating_mul(100) / self.total_bytes).min(100) as u8
    }
}

/// Windows' running CPU time counters (100 ns units, all cores), kept so
/// the next measurement can compare against them instead of waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    /// Kernel + user time; kernel time includes idle time.
    pub total: u64,
    /// When the PC started, in Unix seconds: counters restart at boot.
    pub boot: u64,
}

/// Busy share between two readings of the counters, or `None` when they do
/// not belong together (another boot, or no time passed).
pub fn cpu_percent_between(before: CpuTimes, after: CpuTimes) -> Option<u8> {
    if before.boot.abs_diff(after.boot) > 5 || after.total <= before.total {
        return None;
    }
    let total = after.total - before.total;
    let idle = after.idle.checked_sub(before.idle)?.min(total);
    Some(((total - idle) * 100 / total) as u8)
}

/// How long the CPU is watched when there is no earlier reading to compare
/// against (the first run, or the first after a restart).
#[cfg(windows)]
const CPU_SAMPLE: std::time::Duration = std::time::Duration::from_millis(250);

/// Reads the values `needs` asks for; the rest stay 0 and Windows is not
/// asked for them. A value Windows refuses to give stays 0 too. With
/// `previous` counters from this boot, the CPU load is the average since
/// then and nothing waits; otherwise it is sampled for `CPU_SAMPLE`.
/// Returns the counters to pass next time (`None` when the CPU is not
/// needed).
#[cfg(windows)]
pub fn read_system_stats(
    previous: Option<CpuTimes>,
    needs: &Needs,
) -> (SystemStats, Option<CpuTimes>) {
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn value(&self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_physical: u64,
        available_physical: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
        fn GetTickCount64() -> u64;
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }

    // SAFETY: no arguments; returns milliseconds since boot.
    let uptime_seconds = if needs.cpu || needs.uptime {
        (unsafe { GetTickCount64() }) / 1_000
    } else {
        0
    };
    let boot = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(uptime_seconds);
    let cpu_times = || {
        let (mut idle, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // SAFETY: the three out-parameters are valid, writable FILETIMEs.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
        ok.then(|| CpuTimes {
            idle: idle.value(),
            total: kernel.value() + user.value(),
            boot,
        })
    };
    let mut stats = SystemStats::default();
    let now = if needs.cpu { cpu_times() } else { None };
    let since_previous = previous
        .zip(now)
        .and_then(|(before, after)| cpu_percent_between(before, after));
    let mut latest = now;
    match since_previous {
        Some(percent) => stats.cpu_percent = percent,
        None => {
            if let Some(before) = now {
                std::thread::sleep(CPU_SAMPLE);
                latest = cpu_times();
                if let Some(percent) = latest.and_then(|after| cpu_percent_between(before, after)) {
                    stats.cpu_percent = percent;
                }
            }
        }
    }

    let mut memory = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    // SAFETY: `memory` is a MEMORYSTATUSEX with its length field set.
    if needs.memory && unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
        stats.memory_percent = memory.memory_load.min(100) as u8;
    }

    const DRIVE_FIXED: u32 = 3;
    // SAFETY: no arguments; bit n set means drive letter 'A' + n exists.
    let drive_bits = if needs.drives == Drives::None {
        0
    } else {
        unsafe { GetLogicalDrives() }
    };
    for (index, letter) in ('A'..='Z').enumerate() {
        if drive_bits & (1 << index) == 0 || !needs.drives.includes(letter) {
            continue;
        }
        let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
        // SAFETY: `root` is a NUL-terminated root path such as "C:\".
        if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        // SAFETY: `root` is NUL-terminated and the out-parameters are writable.
        if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, &mut total_free) }
            != 0
        {
            stats.disks.push(DiskSpace {
                letter,
                free_bytes: free,
                total_bytes: total,
            });
        }
    }

    if needs.uptime {
        stats.uptime_seconds = uptime_seconds;
    }
    (stats, latest)
}

#[cfg(not(windows))]
pub fn read_system_stats(
    _previous: Option<CpuTimes>,
    _needs: &Needs,
) -> (SystemStats, Option<CpuTimes>) {
    (SystemStats::default(), None)
}
