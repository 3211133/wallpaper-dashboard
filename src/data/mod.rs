pub mod ical;
pub(crate) mod json;
pub mod refresh;
pub mod rss;

use crate::calendar::CalendarDate;
use json::{array, integer, into_object, reject_unknown, string, take, JsonValue};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

type AppResult<T> = Result<T, Box<dyn Error>>;
pub const MAX_DATA_BYTES: u64 = 1_048_576;
pub const MAX_NEWS_ITEMS: usize = 20;
/// Bound stored events independently of the number a layout displays.
pub const MAX_EVENTS_PER_DAY: usize = 32;
/// Three weeks on screen whether they start on Sunday or Monday: up to 27
/// days (see `calendar::data_window`).
pub const MAX_DAYS: usize = 27;

#[derive(Debug)]
pub struct CalendarSnapshot {
    pub days: Vec<CalendarDay>,
    pub news: Vec<String>,
    pub weather_attribution: Option<String>,
    /// As written in the file (RFC 3339).
    pub generated_at: String,
    pub stale: bool,
}

#[derive(Debug)]
pub struct CalendarDay {
    pub date: CalendarDate,
    pub weather: Option<String>,
    pub events: Vec<String>,
    pub sky: Option<DaySky>,
}

/// Rain chance and daylight for one day, from the weather forecast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DaySky {
    /// Highest chance of precipitation during the day, in percent.
    pub rain: Option<u8>,
    /// Local (hour, minute).
    pub sunrise: (u8, u8),
    pub sunset: (u8, u8),
}

impl DaySky {
    pub fn to_json(self) -> String {
        format!(
            "{{\"rain\":{},\"sunrise\":\"{:02}:{:02}\",\"sunset\":\"{:02}:{:02}\"}}",
            self.rain
                .map(|rain| rain.to_string())
                .unwrap_or_else(|| "null".to_owned()),
            self.sunrise.0,
            self.sunrise.1,
            self.sunset.0,
            self.sunset.1
        )
    }
}

/// Parses "HH:MM" (24-hour).
pub(crate) fn parse_hour_minute(value: &str) -> Result<(u8, u8), String> {
    let (hour, minute) = value
        .split_once(':')
        .ok_or_else(|| format!("'{value}' is not HH:MM"))?;
    let part = |text: &str, limit: u8| {
        if text.len() != 2 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("'{value}' is not HH:MM"));
        }
        let number: u8 = text
            .parse()
            .map_err(|_| format!("'{value}' is not HH:MM"))?;
        if number > limit {
            return Err(format!("'{value}' is not a valid time"));
        }
        Ok(number)
    };
    Ok((part(hour, 23)?, part(minute, 59)?))
}

fn read_sky(value: JsonValue, context: &str) -> Result<Option<DaySky>, String> {
    if matches!(value, JsonValue::Null) {
        return Ok(None);
    }
    let mut object = into_object(value, context)?;
    reject_unknown(&object, &["rain", "sunrise", "sunset"], context)?;
    let rain = match take(&mut object, "rain")? {
        JsonValue::Null => None,
        value => {
            let rain = integer(value, &format!("{context}.rain"))?;
            if rain > 100 {
                return Err(format!("{context}.rain must be between 0 and 100"));
            }
            Some(rain as u8)
        }
    };
    let time = |object: &mut BTreeMap<String, JsonValue>, key: &str| {
        let text = string(take(object, key)?, &format!("{context}.{key}"))?;
        parse_hour_minute(&text).map_err(|message| format!("{context}.{key}: {message}"))
    };
    Ok(Some(DaySky {
        rain,
        sunrise: time(&mut object, "sunrise")?,
        sunset: time(&mut object, "sunset")?,
    }))
}

/// Parses and validates a calendar JSON document (schema version 2).
pub fn parse_data(input: &str) -> AppResult<CalendarSnapshot> {
    // A file saved as UTF-8 with a BOM (PowerShell 5.1) is still JSON.
    let input = input.trim_start_matches('\u{feff}');
    if input.len() as u64 > MAX_DATA_BYTES {
        return Err(format!("JSON input exceeds the {} byte limit", MAX_DATA_BYTES).into());
    }
    let root = json::parse(input)?;
    let mut root = into_object(root, "root")?;
    let schema_version = integer(take(&mut root, "schema_version")?, "schema_version")?;
    if schema_version != 2 {
        return Err("schema_version must be 2".into());
    }
    let generated_at = string(take(&mut root, "generated_at")?, "generated_at")?;
    let generated_epoch =
        timestamp_to_epoch(&generated_at).map_err(|message| format!("generated_at: {message}"))?;
    let mut snapshot = read_calendar_data(root, generated_epoch)?;
    snapshot.generated_at = generated_at;
    Ok(snapshot)
}

/// Reads and validates a calendar JSON file.
pub fn read_file(path: &Path) -> AppResult<CalendarSnapshot> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if metadata.len() > MAX_DATA_BYTES {
        return Err(format!(
            "{} exceeds the {} byte JSON input limit",
            path.display(),
            MAX_DATA_BYTES
        )
        .into());
    }
    let json = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_data(&json).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn read_calendar_data(
    mut root: BTreeMap<String, JsonValue>,
    generated_epoch: i64,
) -> AppResult<CalendarSnapshot> {
    reject_unknown(
        &root,
        &["stale_after_seconds", "days", "news", "weather_attribution"],
        "root",
    )?;
    let stale_after_seconds = match root.remove("stale_after_seconds") {
        Some(JsonValue::Number(value)) => {
            let seconds = value
                .as_u64()
                .and_then(|seconds| u32::try_from(seconds).ok())
                .ok_or("stale_after_seconds must be an integer")?;
            if seconds > 31_536_000 {
                return Err("stale_after_seconds must be between 0 and 31536000".into());
            }
            seconds
        }
        Some(_) => return Err("stale_after_seconds must be an integer".into()),
        None => 3600,
    };
    let weather_attribution = match root.remove("weather_attribution") {
        Some(JsonValue::Null) | None => None,
        Some(value) => Some(bounded_text(value, "weather_attribution", 120)?),
    };

    let raw_days = array(take(&mut root, "days")?, "days")?;
    if raw_days.len() > MAX_DAYS {
        return Err(format!("days may contain at most {MAX_DAYS} entries").into());
    }
    let mut seen_dates = std::collections::HashSet::new();
    let mut days = Vec::with_capacity(raw_days.len());
    for (index, raw_day) in raw_days.into_iter().enumerate() {
        let context = format!("days[{index}]");
        let mut object = into_object(raw_day, &context)?;
        reject_unknown(&object, &["date", "weather", "events", "sky"], &context)?;

        let date_text = bounded_text(take(&mut object, "date")?, "date", 10)?;
        let date = CalendarDate::parse(&date_text)
            .map_err(|message| format!("{context}.date: {message}"))?;
        if !seen_dates.insert(date) {
            return Err(format!("{context}.date '{}' is duplicated", date.iso_label()).into());
        }

        let weather = match take(&mut object, "weather")? {
            JsonValue::Null => None,
            value => Some(normalize_display_text(bounded_text(value, "weather", 120)?)),
        };
        let raw_events = array(take(&mut object, "events")?, "events")?;
        if raw_events.len() > MAX_EVENTS_PER_DAY {
            return Err(format!(
                "{context}.events may contain at most {MAX_EVENTS_PER_DAY} entries"
            )
            .into());
        }
        let events = raw_events
            .into_iter()
            .enumerate()
            .map(|(event_index, event)| {
                bounded_text(event, &format!("{context}.events[{event_index}]"), 180)
                    .map(normalize_display_text)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let sky = match object.remove("sky") {
            Some(value) => read_sky(value, &format!("{context}.sky"))?,
            None => None,
        };
        days.push(CalendarDay {
            date,
            weather,
            events,
            sky,
        });
    }
    days.sort_by_key(|day| day.date);

    let raw_news = array(take(&mut root, "news")?, "news")?;
    if raw_news.len() > MAX_NEWS_ITEMS {
        return Err(format!("news may contain at most {MAX_NEWS_ITEMS} entries").into());
    }
    let news = raw_news
        .into_iter()
        .enumerate()
        .map(|(index, headline)| {
            bounded_text(headline, &format!("news[{index}]"), 220).map(normalize_display_text)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let stale = stale_after_seconds > 0
        && now.saturating_sub(generated_epoch) > i64::from(stale_after_seconds);

    Ok(CalendarSnapshot {
        days,
        news,
        weather_attribution,
        generated_at: String::new(),
        stale,
    })
}

fn normalize_display_text(value: String) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn bounded_text(value: JsonValue, field: &str, max_chars: usize) -> Result<String, String> {
    let value = string(value, field)?;
    if value.chars().count() > max_chars {
        return Err(format!("{field} exceeds {max_chars} characters"));
    }
    Ok(value)
}

fn timestamp_to_epoch(value: &str) -> Result<i64, String> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return Err("expected RFC 3339 timestamp with a timezone".to_owned());
    }
    let number = |start: usize, end: usize| -> Result<i64, String> {
        let part = value
            .get(start..end)
            .ok_or_else(|| "invalid timestamp".to_owned())?;
        if !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("invalid timestamp digits".to_owned());
        }
        part.parse()
            .map_err(|_| "invalid timestamp digits".to_owned())
    };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let day = number(8, 10)?;
    let hour = number(11, 13)?;
    let minute = number(14, 16)?;
    let second = number(17, 19)?;
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return Err("month is out of range".to_owned()),
    };
    if day < 1 || day > month_days || hour > 23 || minute > 59 || second > 59 {
        return Err("date or time component is out of range".to_owned());
    }

    let mut position = 19;
    if bytes.get(position) == Some(&b'.') {
        position += 1;
        let fraction_start = position;
        while bytes.get(position).is_some_and(u8::is_ascii_digit) {
            position += 1;
        }
        if position == fraction_start {
            return Err("fractional seconds must contain digits".to_owned());
        }
    }
    let offset_seconds = match bytes.get(position) {
        Some(b'Z') if position + 1 == bytes.len() => 0,
        Some(sign @ (b'+' | b'-'))
            if position + 6 == bytes.len() && bytes.get(position + 3) == Some(&b':') =>
        {
            let offset_hour = number(position + 1, position + 3)?;
            let offset_minute = number(position + 4, position + 6)?;
            if offset_hour > 23 || offset_minute > 59 {
                return Err("timezone offset is out of range".to_owned());
            }
            let magnitude = offset_hour * 3_600 + offset_minute * 60;
            if *sign == b'+' {
                magnitude
            } else {
                -magnitude
            }
        }
        _ => return Err("timezone offset is required in RFC 3339 format".to_owned()),
    };

    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Ok(days * 86_400 + hour * 3_600 + minute * 60 + second - offset_seconds)
}

#[cfg(test)]
mod tests {
    use super::{parse_data, MAX_DATA_BYTES};

    #[test]
    fn parses_calendar_json_v2_fixture() {
        let data = parse_data(include_str!(
            "../../examples/calendar-dashboard-data-v2.json"
        ))
        .unwrap();
        assert!(!data.days.is_empty());
        let with_bom = format!(
            "\u{feff}{}",
            include_str!("../../examples/calendar-dashboard-data-v2.json")
        );
        assert_eq!(parse_data(&with_bom).unwrap().days.len(), data.days.len());
    }

    #[test]
    fn rejects_invalid_json_and_unknown_schema_versions() {
        assert!(parse_data("{").is_err());
        assert!(
            parse_data(r#"{"schema_version":3,"generated_at":"2026-12-15T00:00:00Z"}"#)
                .unwrap_err()
                .to_string()
                .contains("schema_version must be 2")
        );
    }

    #[test]
    fn stale_follows_the_age_of_generated_at() {
        let snapshot = |generated_at: &str, stale_after: u32| {
            parse_data(&format!(
                r#"{{"schema_version":2,"generated_at":"{generated_at}","stale_after_seconds":{stale_after},"days":[],"news":[]}}"#
            ))
            .unwrap()
        };
        assert!(snapshot("2000-01-01T00:00:00Z", 3600).stale);
        assert!(
            !snapshot("2000-01-01T00:00:00Z", 0).stale,
            "0 turns STALE off"
        );
        assert!(!snapshot("2999-01-01T00:00:00Z", 3600).stale);
    }

    #[test]
    fn rejects_json_over_the_existing_size_limit() {
        let oversized = " ".repeat(MAX_DATA_BYTES as usize + 1);
        assert!(parse_data(&oversized)
            .unwrap_err()
            .to_string()
            .contains("JSON input exceeds"));
    }
}
