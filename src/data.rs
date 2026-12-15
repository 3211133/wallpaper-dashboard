use crate::calendar::CalendarDate;
use std::collections::BTreeMap;
use std::error::Error;
use std::time::{SystemTime, UNIX_EPOCH};

type AppResult<T> = Result<T, Box<dyn Error>>;
pub const MAX_DATA_BYTES: u64 = 1_048_576;
pub const MAX_NEWS_ITEMS: usize = 20;
const MAX_ITEMS: usize = 32;

#[derive(Debug)]
pub struct DataSnapshot {
    pub items: Vec<DataItem>,
    pub calendar: Option<CalendarSnapshot>,
}

#[derive(Debug)]
pub struct CalendarSnapshot {
    pub days: Vec<CalendarDay>,
    pub news: Vec<String>,
    pub weather_attribution: Option<String>,
    pub stale: bool,
}

#[derive(Debug)]
pub struct CalendarDay {
    pub date: CalendarDate,
    pub weather: Option<String>,
    pub events: Vec<String>,
}

#[derive(Debug)]
pub struct DataItem {
    pub label: String,
    pub value: Option<String>,
    pub state: ItemState,
    pub stale: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum ItemState {
    Ok,
    Warning,
    Error,
    Unknown,
}

impl ItemState {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "ok" => Ok(Self::Ok),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            "unknown" => Ok(Self::Unknown),
            _ => Err(format!("invalid item state '{value}'")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum JsonValue {
    Null,
    Bool,
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

pub(crate) fn parse_json_value(input: &str) -> Result<JsonValue, String> {
    JsonParser::new(input).parse()
}

pub fn parse_data(input: &str) -> AppResult<DataSnapshot> {
    if input.len() as u64 > MAX_DATA_BYTES {
        return Err(format!("JSON input exceeds the {} byte limit", MAX_DATA_BYTES).into());
    }
    let root = parse_json_value(input)?;
    let mut root = into_object(root, "root")?;
    let schema_version = integer(take(&mut root, "schema_version")?, "schema_version")?;
    let generated_at = string(take(&mut root, "generated_at")?, "generated_at")?;
    let generated_epoch =
        timestamp_to_epoch(&generated_at).map_err(|message| format!("generated_at: {message}"))?;
    if schema_version == 2 {
        return read_calendar_data(root, generated_epoch);
    }
    if schema_version != 1 {
        return Err("schema_version must be 1 or 2".into());
    }
    reject_unknown(&root, &["items"], "root")?;
    let raw_items = array(take(&mut root, "items")?, "items")?;
    if raw_items.len() > MAX_ITEMS {
        return Err(format!("items may contain at most {MAX_ITEMS} entries").into());
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let mut seen_ids = std::collections::HashSet::new();
    let mut items = Vec::with_capacity(raw_items.len());
    for (index, raw_item) in raw_items.into_iter().enumerate() {
        let context = format!("items[{index}]");
        let mut object = into_object(raw_item, &context)?;
        reject_unknown(
            &object,
            &[
                "id",
                "label",
                "value",
                "state",
                "source",
                "updated_at",
                "stale_after_seconds",
                "detail",
            ],
            &context,
        )?;

        let id = string(take(&mut object, "id")?, "id")?;
        if id.is_empty()
            || id.chars().count() > 64
            || !id
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character))
        {
            return Err(format!(
                "{context}.id must be 1-64 ASCII letters, digits, '.', '_' or '-'"
            )
            .into());
        }
        if !seen_ids.insert(id.clone()) {
            return Err(format!("{context}.id '{id}' is duplicated").into());
        }

        let label = bounded_text(take(&mut object, "label")?, "label", 80)?;
        if label.trim().is_empty() {
            return Err(format!("{context}.label must not be empty").into());
        }
        let value = nullable_bounded_text(take(&mut object, "value")?, "value", 300)?;
        let state_text = string(take(&mut object, "state")?, "state")?;
        let state =
            ItemState::parse(&state_text).map_err(|message| format!("{context}.{message}"))?;
        let source = bounded_text(take(&mut object, "source")?, "source", 80)?;
        if source.trim().is_empty() {
            return Err(format!("{context}.source must not be empty").into());
        }

        let updated_at = nullable_bounded_text(take(&mut object, "updated_at")?, "updated_at", 64)?;
        let updated_epoch = match updated_at.as_deref() {
            Some(value) => Some(
                timestamp_to_epoch(value)
                    .map_err(|message| format!("{context}.updated_at: {message}"))?,
            ),
            None => None,
        };
        if value.is_none() && !matches!(state, ItemState::Unknown | ItemState::Error) {
            return Err(
                format!("{context}.value may be null only for unknown or error state").into(),
            );
        }
        if updated_at.is_none() && !matches!(state, ItemState::Unknown) {
            return Err(format!("{context}.updated_at may be null only for unknown state").into());
        }

        let stale_after = match object.remove("stale_after_seconds") {
            Some(JsonValue::Number(value)) => {
                let seconds: u32 = value
                    .parse()
                    .map_err(|_| format!("{context}.stale_after_seconds must be an integer"))?;
                if seconds > 31_536_000 {
                    return Err(format!(
                        "{context}.stale_after_seconds must be between 0 and 31536000"
                    )
                    .into());
                }
                seconds
            }
            Some(_) => {
                return Err(format!("{context}.stale_after_seconds must be an integer").into())
            }
            None => 300,
        };
        let detail = match object.remove("detail") {
            Some(JsonValue::Null) | None => None,
            Some(value) => Some(bounded_text(value, "detail", 500)?),
        };
        let stale = stale_after > 0
            && updated_epoch
                .is_some_and(|timestamp| now.saturating_sub(timestamp) > stale_after as i64);
        items.push(DataItem {
            label,
            value,
            state,
            stale,
            detail,
        });
    }
    Ok(DataSnapshot {
        items,
        calendar: None,
    })
}

fn read_calendar_data(
    mut root: BTreeMap<String, JsonValue>,
    generated_epoch: i64,
) -> AppResult<DataSnapshot> {
    reject_unknown(
        &root,
        &["stale_after_seconds", "days", "news", "weather_attribution"],
        "root",
    )?;
    let stale_after_seconds = match root.remove("stale_after_seconds") {
        Some(JsonValue::Number(value)) => {
            let seconds: u32 = value
                .parse()
                .map_err(|_| "stale_after_seconds must be an integer")?;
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
    if raw_days.len() > 21 {
        return Err("days may contain at most 21 entries".into());
    }
    let mut seen_dates = std::collections::HashSet::new();
    let mut days = Vec::with_capacity(raw_days.len());
    for (index, raw_day) in raw_days.into_iter().enumerate() {
        let context = format!("days[{index}]");
        let mut object = into_object(raw_day, &context)?;
        reject_unknown(&object, &["date", "weather", "events"], &context)?;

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
        if raw_events.len() > 5 {
            return Err(format!("{context}.events may contain at most 5 entries").into());
        }
        let events = raw_events
            .into_iter()
            .enumerate()
            .map(|(event_index, event)| {
                bounded_text(event, &format!("{context}.events[{event_index}]"), 180)
                    .map(normalize_display_text)
            })
            .collect::<Result<Vec<_>, _>>()?;
        days.push(CalendarDay {
            date,
            weather,
            events,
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

    Ok(DataSnapshot {
        items: Vec::new(),
        calendar: Some(CalendarSnapshot {
            days,
            news,
            weather_attribution,
            stale,
        }),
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

fn take(object: &mut BTreeMap<String, JsonValue>, key: &str) -> Result<JsonValue, String> {
    object
        .remove(key)
        .ok_or_else(|| format!("missing required field '{key}'"))
}

fn reject_unknown(
    object: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    context: &str,
) -> Result<(), String> {
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("{context} contains unknown field '{key}'"));
    }
    Ok(())
}

fn into_object(value: JsonValue, field: &str) -> Result<BTreeMap<String, JsonValue>, String> {
    match value {
        JsonValue::Object(object) => Ok(object),
        _ => Err(format!("{field} must be an object")),
    }
}

fn array(value: JsonValue, field: &str) -> Result<Vec<JsonValue>, String> {
    match value {
        JsonValue::Array(values) => Ok(values),
        _ => Err(format!("{field} must be an array")),
    }
}

fn string(value: JsonValue, field: &str) -> Result<String, String> {
    match value {
        JsonValue::String(value) => Ok(value),
        _ => Err(format!("{field} must be a string")),
    }
}

fn bounded_text(value: JsonValue, field: &str, max_chars: usize) -> Result<String, String> {
    let value = string(value, field)?;
    if value.chars().count() > max_chars {
        return Err(format!("{field} exceeds {max_chars} characters"));
    }
    Ok(value)
}

fn nullable_bounded_text(
    value: JsonValue,
    field: &str,
    max_chars: usize,
) -> Result<Option<String>, String> {
    match value {
        JsonValue::Null => Ok(None),
        value => bounded_text(value, field, max_chars).map(Some),
    }
}

fn integer(value: JsonValue, field: &str) -> Result<u64, String> {
    match value {
        JsonValue::Number(value) if !value.contains(['.', 'e', 'E']) => value
            .parse()
            .map_err(|_| format!("{field} must be a non-negative integer")),
        _ => Err(format!("{field} must be an integer")),
    }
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

struct JsonParser<'a> {
    input: &'a str,
    cursor: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, cursor: 0 }
    }

    fn parse(mut self) -> Result<JsonValue, String> {
        let value = self.parse_value(0)?;
        self.skip_whitespace();
        if self.cursor != self.input.len() {
            return Err(self.error("unexpected trailing data"));
        }
        Ok(value)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > 64 {
            return Err(self.error("maximum JSON nesting depth exceeded"));
        }
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.parse_literal("true")?;
                Ok(JsonValue::Bool)
            }
            Some(b'f') => {
                self.parse_literal("false")?;
                Ok(JsonValue::Bool)
            }
            Some(b'n') => {
                self.parse_literal("null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            _ => Err(self.error("expected a JSON value")),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.expect(b'{')?;
        self.skip_whitespace();
        let mut object = BTreeMap::new();
        if self.consume(b'}') {
            return Ok(JsonValue::Object(object));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("object key must be a string"));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value(depth)?;
            if object.insert(key.clone(), value).is_some() {
                return Err(self.error(&format!("duplicate object key '{key}'")));
            }
            self.skip_whitespace();
            if self.consume(b'}') {
                break;
            }
            self.expect(b',')?;
        }
        Ok(JsonValue::Object(object))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.expect(b'[')?;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.consume(b']') {
            return Ok(JsonValue::Array(values));
        }
        loop {
            values.push(self.parse_value(depth)?);
            self.skip_whitespace();
            if self.consume(b']') {
                break;
            }
            self.expect(b',')?;
        }
        Ok(JsonValue::Array(values))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut output = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| self.error("unterminated string"))?;
            match byte {
                b'"' => {
                    self.cursor += 1;
                    return Ok(output);
                }
                b'\\' => {
                    self.cursor += 1;
                    let escape = self
                        .peek()
                        .ok_or_else(|| self.error("incomplete string escape"))?;
                    self.cursor += 1;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => output.push(self.parse_unicode_escape()?),
                        _ => return Err(self.error("invalid string escape")),
                    }
                }
                0..=0x1f => return Err(self.error("unescaped control character in string")),
                _ => {
                    let character = self.input[self.cursor..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error("invalid UTF-8"))?;
                    output.push(character);
                    self.cursor += character.len_utf8();
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let first = self.parse_hex_quad()?;
        let scalar = if (0xd800..=0xdbff).contains(&first) {
            if self.input.as_bytes().get(self.cursor..self.cursor + 2) != Some(b"\\u") {
                return Err(self.error("high surrogate is missing its low surrogate"));
            }
            self.cursor += 2;
            let second = self.parse_hex_quad()?;
            if !(0xdc00..=0xdfff).contains(&second) {
                return Err(self.error("invalid low surrogate"));
            }
            0x1_0000 + (((first - 0xd800) as u32) << 10) + (second - 0xdc00) as u32
        } else if (0xdc00..=0xdfff).contains(&first) {
            return Err(self.error("unexpected low surrogate"));
        } else {
            first as u32
        };
        char::from_u32(scalar).ok_or_else(|| self.error("invalid Unicode scalar value"))
    }

    fn parse_hex_quad(&mut self) -> Result<u16, String> {
        let end = self
            .cursor
            .checked_add(4)
            .ok_or_else(|| self.error("invalid Unicode escape"))?;
        let part = self
            .input
            .get(self.cursor..end)
            .ok_or_else(|| self.error("incomplete Unicode escape"))?;
        let value =
            u16::from_str_radix(part, 16).map_err(|_| self.error("invalid Unicode escape"))?;
        self.cursor = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<String, String> {
        let start = self.cursor;
        self.consume(b'-');
        match self.peek() {
            Some(b'0') => {
                self.cursor += 1;
                if self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                    return Err(self.error("leading zero in number"));
                }
            }
            Some(b'1'..=b'9') => {
                while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                    self.cursor += 1;
                }
            }
            _ => return Err(self.error("invalid number")),
        }
        if self.consume(b'.') {
            let fraction_start = self.cursor;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.cursor += 1;
            }
            if self.cursor == fraction_start {
                return Err(self.error("fraction requires digits"));
            }
        }
        if self.peek().is_some_and(|byte| byte == b'e' || byte == b'E') {
            self.cursor += 1;
            if self.peek().is_some_and(|byte| byte == b'+' || byte == b'-') {
                self.cursor += 1;
            }
            let exponent_start = self.cursor;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.cursor += 1;
            }
            if self.cursor == exponent_start {
                return Err(self.error("exponent requires digits"));
            }
        }
        Ok(self.input[start..self.cursor].to_owned())
    }

    fn parse_literal(&mut self, literal: &str) -> Result<(), String> {
        if self.input[self.cursor..].starts_with(literal) {
            self.cursor += literal.len();
            Ok(())
        } else {
            Err(self.error("invalid literal"))
        }
    }

    fn skip_whitespace(&mut self) {
        while self
            .peek()
            .is_some_and(|byte| matches!(byte, b' ' | b'\n' | b'\r' | b'\t'))
        {
            self.cursor += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.as_bytes().get(self.cursor).copied()
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), String> {
        if self.consume(expected) {
            Ok(())
        } else {
            Err(self.error(&format!("expected '{}'", expected as char)))
        }
    }

    fn error(&self, message: &str) -> String {
        format!("JSON parse error at byte {}: {message}", self.cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_data, MAX_DATA_BYTES};

    #[test]
    fn parses_json_v1_fixture() {
        let data = parse_data(include_str!("../examples/dashboard-data-v1.json")).unwrap();
        assert!(!data.items.is_empty());
        assert!(data.calendar.is_none());
    }

    #[test]
    fn parses_calendar_json_v2_fixture() {
        let data = parse_data(include_str!("../examples/calendar-dashboard-data-v2.json")).unwrap();
        assert!(data.items.is_empty());
        assert!(data.calendar.is_some());
    }

    #[test]
    fn rejects_invalid_json_and_unknown_schema_versions() {
        assert!(parse_data("{").is_err());
        assert!(
            parse_data(r#"{"schema_version":3,"generated_at":"2026-12-15T00:00:00Z"}"#)
                .unwrap_err()
                .to_string()
                .contains("schema_version must be 1 or 2")
        );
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
