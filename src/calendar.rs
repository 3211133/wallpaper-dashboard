#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    pub fn parse(value: &str) -> Result<Self, String> {
        let bytes = value.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err("expected YYYY-MM-DD date".to_owned());
        }
        if !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
        {
            return Err("date contains non-digit characters".to_owned());
        }

        let year = value[0..4]
            .parse::<u16>()
            .map_err(|_| "date year is out of range".to_owned())?;
        let month = value[5..7]
            .parse::<u8>()
            .map_err(|_| "date month is out of range".to_owned())?;
        let day = value[8..10]
            .parse::<u8>()
            .map_err(|_| "date day is out of range".to_owned())?;
        let date = Self { year, month, day };
        if !date.is_valid() {
            return Err("date component is out of range".to_owned());
        }
        Ok(date)
    }

    pub fn is_valid(self) -> bool {
        self.year > 0
            && self.month >= 1
            && self.month <= 12
            && self.day >= 1
            && self.day <= self.days_in_month()
    }

    pub fn days_in_month(self) -> u8 {
        match self.month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if is_leap_year(self.year) => 29,
            2 => 28,
            _ => 0,
        }
    }

    pub fn weekday_monday_zero(self) -> usize {
        let month = i64::from(self.month);
        let a = (14 - month) / 12;
        let year = i64::from(self.year) + 4800 - a;
        let shifted_month = month + 12 * a - 3;
        let julian_day =
            i64::from(self.day) + (153 * shifted_month + 2) / 5 + 365 * year + year / 4
                - year / 100
                + year / 400
                - 32_045;
        julian_day.rem_euclid(7) as usize
    }

    pub fn add_days(self, offset: i32) -> Self {
        let mut date = self;
        if offset >= 0 {
            for _ in 0..offset {
                if date.day < date.days_in_month() {
                    date.day += 1;
                } else if date.month < 12 {
                    date.month += 1;
                    date.day = 1;
                } else {
                    date.year += 1;
                    date.month = 1;
                    date.day = 1;
                }
            }
        } else {
            for _ in 0..offset.unsigned_abs() {
                if date.day > 1 {
                    date.day -= 1;
                } else if date.month > 1 {
                    date.month -= 1;
                    date.day = date.days_in_month();
                } else {
                    date.year -= 1;
                    date.month = 12;
                    date.day = 31;
                }
            }
        }
        date
    }

    pub fn is_saturday(self) -> bool {
        self.weekday_monday_zero() == 5
    }

    pub fn is_sunday(self) -> bool {
        self.weekday_monday_zero() == 6
    }

    /// Japanese national holiday name, including substitute holidays
    /// (振替休日) and days between two holidays (国民の休日).
    /// Covers the current rules for 2022–2099; other years return None.
    pub fn holiday_name(self) -> Option<&'static str> {
        if !(2022..=2099).contains(&self.year) {
            return None;
        }
        if let Some(name) = base_holiday(self) {
            return Some(name);
        }
        // A holiday on Sunday moves to the next day that is not a holiday.
        let mut previous = self.add_days(-1);
        while base_holiday(previous).is_some() {
            if previous.is_sunday() {
                return Some("振替休日");
            }
            previous = previous.add_days(-1);
        }
        if !self.is_sunday()
            && base_holiday(self.add_days(-1)).is_some()
            && base_holiday(self.add_days(1)).is_some()
        {
            return Some("国民の休日");
        }
        None
    }

    pub fn iso_label(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The first day of each calendar week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekStart {
    Sunday,
    Monday,
}

impl WeekStart {
    pub fn key(self) -> &'static str {
        match self {
            WeekStart::Sunday => "sunday",
            WeekStart::Monday => "monday",
        }
    }
}

/// This week and the next two, each starting on `start`.
pub fn three_weeks(today: CalendarDate, start: WeekStart) -> [CalendarDate; 21] {
    let first = week_start_of(today, start);
    std::array::from_fn(|index| first.add_days(index as i32))
}

fn week_start_of(today: CalendarDate, start: WeekStart) -> CalendarDate {
    let since_start = match start {
        WeekStart::Monday => today.weekday_monday_zero(),
        WeekStart::Sunday => (today.weekday_monday_zero() + 1) % 7,
    };
    today.add_days(-(since_start as i32))
}

/// Days the data file covers: the three weeks on screen whichever day the
/// week starts on, so the layout can change it without a new refresh.
/// 22 days, or 27 on a Sunday (a Monday-start week began six days ago).
pub fn data_window(today: CalendarDate) -> Vec<CalendarDate> {
    let sunday = week_start_of(today, WeekStart::Sunday);
    let monday = week_start_of(today, WeekStart::Monday);
    let (first, last) = if sunday <= monday {
        (sunday, monday.add_days(20))
    } else {
        (monday, sunday.add_days(20))
    };
    let mut days = Vec::with_capacity(27);
    let mut date = first;
    while date <= last {
        days.push(date);
        date = date.add_days(1);
    }
    days
}

/// Which days count as holidays: Japan's national holidays (unless turned
/// off) and days of one's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holidays {
    pub national: bool,
    pub own: Vec<(CalendarDate, String)>,
}

impl Default for Holidays {
    fn default() -> Self {
        Holidays {
            national: true,
            own: Vec::new(),
        }
    }
}

impl Holidays {
    pub fn name(&self, date: CalendarDate) -> Option<&str> {
        self.own
            .iter()
            .find(|(day, _)| *day == date)
            .map(|(_, name)| name.as_str())
            .or_else(|| self.national.then(|| date.holiday_name()).flatten())
    }
}

/// Holidays fixed by law, before substitute and in-between days.
fn base_holiday(date: CalendarDate) -> Option<&'static str> {
    let nth_monday = |n: u8| date.weekday_monday_zero() == 0 && (date.day - 1) / 7 + 1 == n;
    match (date.month, date.day) {
        (1, 1) => Some("元日"),
        (1, _) if nth_monday(2) => Some("成人の日"),
        (2, 11) => Some("建国記念の日"),
        (2, 23) => Some("天皇誕生日"),
        (3, day) if day == equinox_day(date.year, 20.8431) => Some("春分の日"),
        (4, 29) => Some("昭和の日"),
        (5, 3) => Some("憲法記念日"),
        (5, 4) => Some("みどりの日"),
        (5, 5) => Some("こどもの日"),
        (7, _) if nth_monday(3) => Some("海の日"),
        (8, 11) => Some("山の日"),
        (9, _) if nth_monday(3) => Some("敬老の日"),
        (9, day) if day == equinox_day(date.year, 23.2488) => Some("秋分の日"),
        (10, _) if nth_monday(2) => Some("スポーツの日"),
        (11, 3) => Some("文化の日"),
        (11, 23) => Some("勤労感謝の日"),
        _ => None,
    }
}

/// Standard approximation of the equinox day, valid for 1980–2099.
fn equinox_day(year: u16, base: f64) -> u8 {
    let offset = f64::from(year) - 1980.0;
    (base + 0.242194 * offset - (offset / 4.0).floor()).floor() as u8
}

fn is_leap_year(year: u16) -> bool {
    year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100))
}

#[cfg(test)]
mod tests {
    use super::{data_window, three_weeks, CalendarDate, Holidays, WeekStart};

    fn current_three_weeks(today: CalendarDate) -> [CalendarDate; 21] {
        three_weeks(today, WeekStart::Sunday)
    }

    #[test]
    fn weeks_can_start_on_monday_and_the_data_covers_both() {
        // 2026-12-20 is a Sunday.
        let monday_weeks = three_weeks(date(2026, 12, 20), WeekStart::Monday);
        assert_eq!(monday_weeks[0], date(2026, 12, 14));
        assert_eq!(monday_weeks[20], date(2027, 1, 3));
        let window = data_window(date(2026, 12, 20));
        assert_eq!(window.len(), 27);
        assert_eq!(window[0], date(2026, 12, 14));
        assert_eq!(window[26], date(2027, 1, 9));
        assert_eq!(window.len(), crate::data::MAX_DAYS);
        // On a Wednesday the two starts are a day apart.
        let window = data_window(date(2026, 12, 16));
        assert_eq!(window[0], date(2026, 12, 13));
        assert_eq!(window.len(), 22);
    }

    #[test]
    fn own_holidays_come_first_and_national_ones_can_be_turned_off() {
        let mut holidays = Holidays::default();
        assert_eq!(holidays.name(date(2027, 1, 1)), Some("元日"));
        holidays
            .own
            .push((date(2026, 12, 29), "年末休み".to_owned()));
        assert_eq!(holidays.name(date(2026, 12, 29)), Some("年末休み"));
        holidays.national = false;
        assert_eq!(holidays.name(date(2027, 1, 1)), None);
        assert_eq!(holidays.name(date(2026, 12, 29)), Some("年末休み"));
    }

    fn date(year: u16, month: u8, day: u8) -> CalendarDate {
        CalendarDate { year, month, day }
    }

    #[test]
    fn weeks_start_on_sunday() {
        let weeks = current_three_weeks(date(2026, 12, 16));
        assert_eq!(weeks[0], date(2026, 12, 13));
        assert!(weeks[0].is_sunday());
        assert!(weeks[6].is_saturday());
        assert_eq!(
            current_three_weeks(date(2026, 12, 13))[0],
            date(2026, 12, 13)
        );
        assert_eq!(
            current_three_weeks(date(2026, 12, 19))[0],
            date(2026, 12, 13)
        );
    }

    #[test]
    fn japanese_holidays_for_2026() {
        let cases = [
            ((1, 1), "元日"),
            ((1, 12), "成人の日"),
            ((3, 20), "春分の日"),
            ((5, 3), "憲法記念日"),
            ((5, 6), "振替休日"),
            ((7, 20), "海の日"),
            ((9, 21), "敬老の日"),
            ((9, 22), "国民の休日"),
            ((9, 23), "秋分の日"),
            ((10, 12), "スポーツの日"),
            ((11, 23), "勤労感謝の日"),
        ];
        for ((month, day), name) in cases {
            assert_eq!(
                date(2026, month, day).holiday_name(),
                Some(name),
                "{month}/{day}"
            );
        }
        assert_eq!(date(2026, 12, 16).holiday_name(), None);
        assert_eq!(date(2026, 5, 7).holiday_name(), None);
        assert_eq!(date(2025, 3, 20).holiday_name(), Some("春分の日"));
        assert_eq!(date(2024, 2, 12).holiday_name(), Some("振替休日"));
    }
}
