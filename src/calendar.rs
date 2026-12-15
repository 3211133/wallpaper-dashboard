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

    pub fn weekday_label(self) -> &'static str {
        ["月", "火", "水", "木", "金", "土", "日"][self.weekday_monday_zero()]
    }

    pub fn iso_label(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

pub fn current_three_weeks(today: CalendarDate) -> [CalendarDate; 21] {
    let monday = today.add_days(-(today.weekday_monday_zero() as i32));
    std::array::from_fn(|index| monday.add_days(index as i32))
}

fn is_leap_year(year: u16) -> bool {
    year % 400 == 0 || (year % 4 == 0 && year % 100 != 0)
}
