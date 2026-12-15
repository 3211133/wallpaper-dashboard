//! This PC's load and state: CPU, memory, fixed drives and uptime.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemStats {
    /// Busy share of all cores over a short sample, in percent.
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

/// How long the CPU is watched to measure its load.
#[cfg(windows)]
const CPU_SAMPLE: std::time::Duration = std::time::Duration::from_millis(250);

/// Reads the current values. A value Windows refuses to give stays 0.
#[cfg(windows)]
pub fn read_system_stats() -> SystemStats {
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

    let cpu_times = || {
        let (mut idle, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // SAFETY: the three out-parameters are valid, writable FILETIMEs.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
        // Kernel time includes idle time.
        ok.then(|| (idle.value(), kernel.value() + user.value()))
    };
    let mut stats = SystemStats::default();
    if let Some((idle_before, total_before)) = cpu_times() {
        std::thread::sleep(CPU_SAMPLE);
        if let Some((idle_after, total_after)) = cpu_times() {
            let total = total_after.saturating_sub(total_before);
            let idle = idle_after.saturating_sub(idle_before).min(total);
            if let Some(percent) = ((total - idle) * 100).checked_div(total) {
                stats.cpu_percent = percent as u8;
            }
        }
    }

    let mut memory = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    // SAFETY: `memory` is a MEMORYSTATUSEX with its length field set.
    if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
        stats.memory_percent = memory.memory_load.min(100) as u8;
    }

    const DRIVE_FIXED: u32 = 3;
    // SAFETY: no arguments; bit n set means drive letter 'A' + n exists.
    let drive_bits = unsafe { GetLogicalDrives() };
    for (index, letter) in ('A'..='Z').enumerate() {
        if drive_bits & (1 << index) == 0 {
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

    // SAFETY: no arguments; returns milliseconds since boot.
    stats.uptime_seconds = unsafe { GetTickCount64() } / 1_000;
    stats
}

#[cfg(not(windows))]
pub fn read_system_stats() -> SystemStats {
    SystemStats::default()
}
