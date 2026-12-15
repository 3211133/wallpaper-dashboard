#[derive(Debug, Clone, Copy)]
pub struct LocalDateTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
}

impl LocalDateTime {
    pub fn date_label(self) -> String {
        format!("{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }

    pub fn time_label(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

pub fn now_local() -> LocalDateTime {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }

    let mut system_time = SystemTime::default();
    // SAFETY: Windows fills the writable SYSTEMTIME structure supplied here.
    unsafe { GetLocalTime(&mut system_time) };

    LocalDateTime {
        year: system_time.year,
        month: system_time.month,
        day: system_time.day,
        hour: system_time.hour,
        minute: system_time.minute,
    }
}

pub fn now_utc_timestamp() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTime(system_time: *mut SystemTime);
    }

    let mut system_time = SystemTime::default();
    // SAFETY: Windows fills the writable SYSTEMTIME structure supplied here.
    unsafe { GetSystemTime(&mut system_time) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        system_time.year,
        system_time.month,
        system_time.day,
        system_time.hour,
        system_time.minute,
        system_time.second
    )
}
