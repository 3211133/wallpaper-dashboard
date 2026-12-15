#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderLayout {
    pub region: Region,
    pub title_size: u32,
    pub subtitle_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockLayout {
    pub region: Region,
    pub date_size: u32,
    pub time_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarLayout {
    pub region: Region,
    pub current_week_share: u32,
    pub future_week_share: u32,
    pub week_title_size_current: u32,
    pub week_title_size_future: u32,
    pub date_size_current: u32,
    pub date_size_future: u32,
    pub detail_size_current: u32,
    pub detail_size_future: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsLayout {
    pub region: Region,
    pub title: String,
    pub font_size: u32,
    pub max_items: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub background: [u8; 3],
    pub panel: [u8; 3],
    pub accent: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub header: HeaderLayout,
    pub clock: ClockLayout,
    pub calendar: CalendarLayout,
    pub news: NewsLayout,
}

#[derive(Debug, Clone, Copy)]
pub struct PixelRegion {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Region {
    pub fn pixels(&self, canvas_width: u32, canvas_height: u32) -> PixelRegion {
        let x = scale(self.x, canvas_width);
        let y = scale(self.y, canvas_height);
        let right = scale(self.x + self.width, canvas_width);
        let bottom = scale(self.y + self.height, canvas_height);
        PixelRegion {
            x: x as i32,
            y: y as i32,
            width: (right - x).max(1) as i32,
            height: (bottom - y).max(1) as i32,
        }
    }
}

impl Layout {
    pub fn validate(&self) -> Result<(), String> {
        let regions = [
            ("header", &self.header.region),
            ("clock", &self.clock.region),
            ("calendar", &self.calendar.region),
            ("news", &self.news.region),
        ];
        for (name, region) in regions {
            validate_region(name, region)?;
        }

        for left in 0..regions.len() {
            for right in left + 1..regions.len() {
                if overlaps(regions[left].1, regions[right].1) {
                    return Err(format!(
                        "<{}> overlaps <{}>",
                        regions[left].0, regions[right].0
                    ));
                }
            }
        }

        validate_font_size("header.title-size", self.header.title_size)?;
        validate_font_size("header.subtitle-size", self.header.subtitle_size)?;
        validate_font_size("clock.date-size", self.clock.date_size)?;
        validate_font_size("clock.time-size", self.clock.time_size)?;
        validate_font_size(
            "calendar.week-title-size-current",
            self.calendar.week_title_size_current,
        )?;
        validate_font_size(
            "calendar.week-title-size-future",
            self.calendar.week_title_size_future,
        )?;
        validate_font_size(
            "calendar.date-size-current",
            self.calendar.date_size_current,
        )?;
        validate_font_size("calendar.date-size-future", self.calendar.date_size_future)?;
        validate_font_size(
            "calendar.detail-size-current",
            self.calendar.detail_size_current,
        )?;
        validate_font_size(
            "calendar.detail-size-future",
            self.calendar.detail_size_future,
        )?;
        validate_font_size("news.font-size", self.news.font_size)?;

        if !(2_000..=8_000).contains(&self.calendar.current_week_share) {
            return Err("calendar.current-week-share must be between 20% and 80%".into());
        }
        if self.calendar.future_week_share == 0 {
            return Err("calendar.future-week-share must be greater than 0%".into());
        }
        if u64::from(self.calendar.current_week_share) + u64::from(self.calendar.future_week_share)
            > 10_000
        {
            return Err(
                "calendar.current-week-share and future-week-share must total at most 100%".into(),
            );
        }
        if !(1..=3).contains(&self.news.max_items) {
            return Err("news.max-items must be between 1 and 3".into());
        }
        if self.news.title.trim().is_empty()
            || self.news.title.chars().count() > 40
            || self.news.title.chars().any(char::is_control)
        {
            return Err("news.title must contain 1 to 40 printable characters".into());
        }
        Ok(())
    }
}

pub fn parse_percent(value: &str) -> Result<u32, String> {
    let value = value.trim();
    let number = value
        .strip_suffix('%')
        .ok_or_else(|| format!("'{value}' must end with '%'"))?;
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!(
            "'{value}' must be a percentage with up to 2 decimals"
        ));
    }
    let whole = whole
        .parse::<u32>()
        .map_err(|_| format!("'{value}' is outside the percentage range"))?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u32>().unwrap_or_default() * 10,
        _ => fraction.parse::<u32>().unwrap_or_default(),
    };
    let basis_points = whole
        .checked_mul(100)
        .and_then(|result| result.checked_add(fraction))
        .ok_or_else(|| format!("'{value}' is outside the percentage range"))?;
    if basis_points > 10_000 {
        return Err(format!("'{value}' must be between 0% and 100%"));
    }
    Ok(basis_points)
}

pub fn format_percent(value: u32) -> String {
    format!("{}.{:02}%", value / 100, value % 100)
}

pub fn parse_color(value: &str) -> Result<[u8; 3], String> {
    let bytes = value.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return Err(format!("'{value}' must use #RRGGBB format"));
    }
    let Some(red) = hex_pair(bytes[1], bytes[2]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    let Some(green) = hex_pair(bytes[3], bytes[4]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    let Some(blue) = hex_pair(bytes[5], bytes[6]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    Ok([red, green, blue])
}

pub fn color_string(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn hex_pair(high: u8, low: u8) -> Option<u8> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    Some((value(high)? << 4) | value(low)?)
}

fn scale(value: u32, total: u32) -> u32 {
    ((u64::from(value) * u64::from(total) + 5_000) / 10_000) as u32
}

fn validate_region(name: &str, region: &Region) -> Result<(), String> {
    if region.width == 0 || region.height == 0 {
        return Err(format!("{name} width and height must be greater than 0%"));
    }
    if region.x + region.width > 10_000 || region.y + region.height > 10_000 {
        return Err(format!("{name} must stay within the 100% canvas"));
    }
    Ok(())
}

fn overlaps(left: &Region, right: &Region) -> bool {
    left.x < right.x + right.width
        && right.x < left.x + left.width
        && left.y < right.y + right.height
        && right.y < left.y + left.height
}

fn validate_font_size(name: &str, value: u32) -> Result<(), String> {
    if !(25..=1_000).contains(&value) {
        return Err(format!("{name} must be between 0.25% and 10%"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{format_percent, parse_color, parse_percent, Region};

    #[test]
    fn percentages_round_trip_to_basis_points() {
        let value = parse_percent("2.5%").expect("valid percentage");
        assert_eq!(value, 250);
        assert_eq!(format_percent(value), "2.50%");
    }

    #[test]
    fn percentages_reject_values_outside_canvas() {
        assert!(parse_percent("100.01%").is_err());
        assert!(parse_percent("1.234%").is_err());
    }

    #[test]
    fn percentage_region_scales_to_output_resolution() {
        let region = Region {
            x: 2_500,
            y: 2_500,
            width: 7_500,
            height: 7_500,
        };
        let pixels = region.pixels(1_920, 1_080);
        assert_eq!((pixels.x, pixels.y), (480, 270));
        assert_eq!((pixels.width, pixels.height), (1_440, 810));
    }

    #[test]
    fn colors_use_rgb_hex() {
        assert_eq!(parse_color("#55C2A3").expect("valid color"), [85, 194, 163]);
        assert!(parse_color("55C2A3").is_err());
    }
}
