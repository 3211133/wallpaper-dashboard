#[derive(Debug, Clone, Copy)]
pub struct LocalDateTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
}

impl LocalDateTime {
    /// Fills a date template: {yyyy} {yy} {M} {MM} {d} {dd} {ddd}.
    pub fn format_date(self, template: &str) -> Result<String, String> {
        let date = crate::calendar::CalendarDate {
            year: self.year,
            month: self.month as u8,
            day: self.day as u8,
        };
        let weekday = ["月", "火", "水", "木", "金", "土", "日"][date.weekday_monday_zero()];
        crate::layout::fill_template(
            template,
            &[
                ("yyyy", &format!("{:04}", self.year)),
                ("yy", &format!("{:02}", self.year % 100)),
                ("M", &self.month.to_string()),
                ("MM", &format!("{:02}", self.month)),
                ("d", &self.day.to_string()),
                ("dd", &format!("{:02}", self.day)),
                ("ddd", weekday),
            ],
        )
    }

    /// Fills a time template: {H} {HH} {h} {hh} {mm} {ampm}.
    pub fn format_time(self, template: &str) -> Result<String, String> {
        let twelve = match self.hour % 12 {
            0 => 12,
            hour => hour,
        };
        crate::layout::fill_template(
            template,
            &[
                ("H", &self.hour.to_string()),
                ("HH", &format!("{:02}", self.hour)),
                ("h", &twelve.to_string()),
                ("hh", &format!("{twelve:02}")),
                ("mm", &format!("{:02}", self.minute)),
                ("ampm", if self.hour < 12 { "AM" } else { "PM" }),
            ],
        )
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

/// Minutes east of UTC on this PC right now (540 in Japan).
pub fn local_utc_offset_minutes() -> i64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
        fn GetSystemTime(system_time: *mut SystemTime);
    }

    let mut local = SystemTime::default();
    let mut utc = SystemTime::default();
    // SAFETY: Windows fills the writable SYSTEMTIME structures supplied here.
    unsafe {
        GetLocalTime(&mut local);
        GetSystemTime(&mut utc);
    }
    offset_between(&local, &utc)
}

/// Difference of two readings taken a moment apart, rounded to 15 minutes.
fn offset_between(local: &SystemTime, utc: &SystemTime) -> i64 {
    let minutes = |time: &SystemTime| {
        let (year, month, day) = (
            i64::from(time.year),
            i64::from(time.month),
            i64::from(time.day),
        );
        // Days since 1970-01-01 (proleptic Gregorian).
        let shifted_year = if month <= 2 { year - 1 } else { year };
        let era = shifted_year.div_euclid(400);
        let year_of_era = shifted_year - era * 400;
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let days = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100
            + day_of_year
            - 719_468;
        (days * 1440 + i64::from(time.hour) * 60 + i64::from(time.minute)) * 60
            + i64::from(time.second)
    };
    let seconds = minutes(local) - minutes(utc);
    (seconds as f64 / 900.0).round() as i64 * 15
}

#[cfg(test)]
mod tests {
    use super::{offset_between, SystemTime};

    fn time(day: u16, hour: u16, minute: u16, second: u16) -> SystemTime {
        SystemTime {
            year: 2026,
            month: 12,
            day,
            hour,
            minute,
            second,
            ..SystemTime::default()
        }
    }

    #[test]
    fn offset_is_rounded_and_crosses_midnight() {
        assert_eq!(
            offset_between(&time(20, 8, 59, 59), &time(19, 23, 59, 58)),
            540
        );
        assert_eq!(offset_between(&time(19, 9, 0, 0), &time(19, 0, 0, 1)), 540);
        assert_eq!(
            offset_between(&time(19, 19, 0, 0), &time(20, 0, 0, 0)),
            -300
        );
    }
}
