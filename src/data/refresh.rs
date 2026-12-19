use crate::calendar::{current_three_weeks, CalendarDate};
use crate::clock::{local_utc_offset_minutes, now_local, now_utc_timestamp};
use crate::data::ical::{self, TimeContext};
use crate::data::json::{self, array, into_object, number, quote, string, take, JsonValue};
use crate::data::rss::parse_nhk_rss;
use crate::data::{parse_data, DaySky, MAX_NEWS_ITEMS};
use crate::logging::Logger;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

type AppResult<T> = Result<T, Box<dyn Error>>;

pub const DEFAULT_CONFIG: &str = "data-sources.ini";
pub const DEFAULT_OUTPUT: &str = "data/calendar-dashboard-data-v2.json";
pub const DEFAULT_SCHEDULE_TIME: &str = "06:00";
const MAX_API_RESPONSE_BYTES: usize = 1_048_576;
/// A calendar export holds every past event too, so it can be large.
const MAX_CALENDAR_BYTES: usize = 16 * 1_048_576;
const FORECAST_DAYS: usize = 16;
const DISPLAY_DAYS: i32 = 21;
/// Weather is shown for this week and next week only; the week after is
/// too far out for a useful forecast.
const WEATHER_DAYS: usize = 14;
const STALE_AFTER_SECONDS: u32 = 129_600;
const WEATHER_ATTRIBUTION: &str =
    "Weather: Open-Meteo (CC BY 4.0) https://open-meteo.com/en/license";
/// News feeds used when `data-sources.ini` names none: NHK top stories,
/// then society, politics, economy and international.
const DEFAULT_NEWS_FEEDS: [&str; 5] = [
    "https://news.web.nhk/n-data/conf/na/rss/cat0.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat1.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat4.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat5.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat6.xml",
];

#[derive(Debug, Clone, PartialEq)]
pub struct DataSourceSettings {
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
    /// Secret iCal addresses (e.g. Google Calendar). Empty: events are kept
    /// as they are in the output file.
    pub calendar_urls: Vec<String>,
    /// RSS 2.0 feeds, in order. The first is required (the refresh fails
    /// without it); the rest top up the list and are skipped on failure.
    pub news_feeds: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshReport {
    pub weather_days: usize,
    pub news_items: usize,
    /// Event lines written from the calendars, or `None` when no calendar is
    /// configured or reading one failed (the previous events were kept).
    pub calendar_events: Option<usize>,
}

pub fn read_settings(path: &Path) -> AppResult<DataSourceSettings> {
    let input = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_settings(&input)
}

pub fn parse_settings(input: &str) -> AppResult<DataSourceSettings> {
    let mut values = BTreeMap::new();
    let mut calendar_urls = Vec::new();
    let mut news_feeds = Vec::new();
    for (line_index, line) in input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("settings line {} must use key=value", line_index + 1))?;
        let key = key.trim();
        let value = value.trim();
        if key == "calendar_ics_url" {
            if !value.starts_with("https://") || value.len() > 2048 {
                return Err(format!(
                    "settings line {}: calendar_ics_url must be an https:// address",
                    line_index + 1
                )
                .into());
            }
            calendar_urls.push(value.to_owned());
            continue;
        }
        if key == "news_feed" {
            if !value.starts_with("https://") || value.len() > 2048 {
                return Err(format!(
                    "settings line {}: news_feed must be an https:// address",
                    line_index + 1
                )
                .into());
            }
            news_feeds.push(value.to_owned());
            continue;
        }
        if !matches!(key, "latitude" | "longitude" | "timezone") {
            return Err(format!("unknown data source setting '{key}'").into());
        }
        if values.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(format!("duplicate data source setting '{key}'").into());
        }
    }

    let latitude = values
        .remove("latitude")
        .ok_or("missing data source setting 'latitude'")?
        .parse::<f64>()?;
    let longitude = values
        .remove("longitude")
        .ok_or("missing data source setting 'longitude'")?
        .parse::<f64>()?;
    let timezone = values
        .remove("timezone")
        .ok_or("missing data source setting 'timezone'")?;
    if !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude) {
        return Err("latitude must be between -90 and 90".into());
    }
    if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) {
        return Err("longitude must be between -180 and 180".into());
    }
    if timezone.is_empty()
        || timezone.len() > 64
        || !timezone
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_/-+".contains(character))
    {
        return Err("timezone must be an IANA timezone such as Asia/Tokyo".into());
    }
    Ok(DataSourceSettings {
        latitude,
        longitude,
        timezone,
        calendar_urls,
        news_feeds: if news_feeds.is_empty() {
            DEFAULT_NEWS_FEEDS
                .iter()
                .map(|feed| (*feed).to_owned())
                .collect()
        } else {
            news_feeds
        },
    })
}

pub fn refresh(
    config_path: &Path,
    output_path: &Path,
    logger: &mut Logger,
) -> AppResult<RefreshReport> {
    let settings = read_settings(config_path)?;

    logger.debug("weather.fetch.started", "source=open-meteo")?;
    let weather_response = curl_get(&weather_url(&settings), MAX_API_RESPONSE_BYTES)?;
    let weather_days = parse_weather_response(&weather_response)?;
    logger.debug(
        "weather.fetch.completed",
        &format!("days={}", weather_days.len()),
    )?;

    let (main_feed, other_feeds) = settings
        .news_feeds
        .split_first()
        .ok_or("no news feed is configured")?;
    logger.debug("news.fetch.started", "feed=1")?;
    let top_headlines = parse_nhk_rss(&curl_get(main_feed, MAX_API_RESPONSE_BYTES)?)?;
    let mut category_headlines = Vec::new();
    for (index, url) in other_feeds.iter().enumerate() {
        match curl_get(url, MAX_API_RESPONSE_BYTES)
            .and_then(|response| Ok(parse_nhk_rss(&response)?))
        {
            Ok(headlines) => category_headlines.push(headlines),
            Err(error) => logger.info(
                "news.fetch.skipped",
                &format!("feed={} error={error}", index + 2),
            )?,
        }
    }
    let headlines = combine_headlines(&top_headlines, &category_headlines, MAX_NEWS_ITEMS);
    logger.debug(
        "news.fetch.completed",
        &format!(
            "items={} top={} category_feeds={}",
            headlines.len(),
            top_headlines.len(),
            category_headlines.len()
        ),
    )?;

    let now = now_local();
    let today = CalendarDate {
        year: now.year,
        month: now.month as u8,
        day: now.day as u8,
    };
    let calendar_events = if settings.calendar_urls.is_empty() {
        None
    } else {
        match read_calendars(&settings, today, logger) {
            Ok(events) => Some(events),
            Err(error) => {
                // The address is secret: log only the error, never the URL.
                logger.error(
                    "calendar.fetch.failed",
                    &format!("kept_previous_events=true error={error}"),
                )?;
                None
            }
        }
    };
    let report = merge_and_write(
        &weather_response,
        &headlines,
        calendar_events.as_ref(),
        output_path,
        today,
        &now_utc_timestamp(),
    )?;
    Ok(report)
}

/// Event lines for the 21 days on screen, from every configured calendar.
/// Fails as a whole if any calendar cannot be read, so a half-read set never
/// replaces the events already shown.
fn read_calendars(
    settings: &DataSourceSettings,
    today: CalendarDate,
    logger: &mut Logger,
) -> AppResult<HashMap<CalendarDate, Vec<String>>> {
    let mut feeds = Vec::with_capacity(settings.calendar_urls.len());
    for (index, url) in settings.calendar_urls.iter().enumerate() {
        logger.debug("calendar.fetch.started", &format!("calendar={}", index + 1))?;
        feeds.push(
            curl_get(url, MAX_CALENDAR_BYTES)
                .map_err(|error| format!("calendar {}: {error}", index + 1))?,
        );
    }
    let window = current_three_weeks(today);
    let context = TimeContext {
        local_offset_minutes: local_utc_offset_minutes(),
        local_timezone: settings.timezone.clone(),
    };
    let (events, report) = ical::events_by_day(&feeds, window[0], window[20], &context)?;
    logger.debug(
        "calendar.fetch.completed",
        &format!(
            "calendars={} occurrences={} days={} unsupported_rules={}",
            feeds.len(),
            report.shown,
            events.len(),
            report.skipped_unsupported
        ),
    )?;
    if report.skipped_unsupported > 0 {
        logger.info(
            "calendar.rules.skipped",
            &format!(
                "unsupported_recurring_events={}",
                report.skipped_unsupported
            ),
        )?;
    }
    Ok(events)
}

fn curl_get(url: &str, max_bytes: usize) -> AppResult<String> {
    let config = format!(
        "url = \"{}\"\nsilent\nshow-error\nfail\nmax-time = 30\nmax-filesize = {max_bytes}\n",
        curl_config_escape(url)
    );
    let mut child = Command::new("curl.exe")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "could not start curl.exe for the data request")?;
    let mut stdin = child.stdin.take().ok_or("curl.exe stdin was unavailable")?;
    stdin.write_all(config.as_bytes())?;
    drop(stdin);

    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "HTTPS data request failed (curl exit code {})",
            output.status.code().unwrap_or(1)
        )
        .into());
    }
    if output.stdout.len() > max_bytes {
        return Err(format!("HTTPS response exceeded the {max_bytes}-byte limit").into());
    }
    String::from_utf8(output.stdout).map_err(|_| "HTTPS response was not UTF-8".into())
}

fn curl_config_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\r' | '\n' => {}
            character => escaped.push(character),
        }
    }
    escaped
}

fn weather_url(settings: &DataSourceSettings) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&daily={}&forecast_days={FORECAST_DAYS}&timezone={}&temperature_unit=celsius",
        settings.latitude,
        settings.longitude,
        url_encode(
            "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset"
        ),
        url_encode(&settings.timezone),
    )
}

fn url_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

pub fn parse_weather_response(input: &str) -> AppResult<HashMap<CalendarDate, String>> {
    let mut root = into_object(json::parse(input)?, "weather response")?;
    let mut daily = into_object(take(&mut root, "daily")?, "daily")?;
    let dates = array(take(&mut daily, "time")?, "daily.time")?;
    let codes = array(take(&mut daily, "weather_code")?, "daily.weather_code")?;
    let maximums = array(
        take(&mut daily, "temperature_2m_max")?,
        "daily.temperature_2m_max",
    )?;
    let minimums = array(
        take(&mut daily, "temperature_2m_min")?,
        "daily.temperature_2m_min",
    )?;
    if dates.len() > FORECAST_DAYS
        || dates.len() != codes.len()
        || dates.len() != maximums.len()
        || dates.len() != minimums.len()
    {
        return Err("Open-Meteo daily arrays have inconsistent lengths".into());
    }

    let mut forecasts = HashMap::with_capacity(dates.len());
    for index in 0..dates.len() {
        let date_text = string(dates[index].clone(), "daily.time[]")?;
        let date = CalendarDate::parse(&date_text)
            .map_err(|message| format!("Open-Meteo date: {message}"))?;
        // Open-Meteo sends null for days past the model horizon: no forecast.
        if [&codes[index], &maximums[index], &minimums[index]]
            .iter()
            .any(|value| matches!(value, JsonValue::Null))
        {
            continue;
        }
        let code = number(codes[index].clone(), "daily.weather_code[]")?
            .parse::<u16>()
            .map_err(|_| "Open-Meteo weather_code must be an integer")?;
        let maximum = number(maximums[index].clone(), "daily.temperature_2m_max[]")?
            .parse::<f64>()
            .map_err(|_| "Open-Meteo maximum temperature must be numeric")?;
        let minimum = number(minimums[index].clone(), "daily.temperature_2m_min[]")?
            .parse::<f64>()
            .map_err(|_| "Open-Meteo minimum temperature must be numeric")?;
        if !maximum.is_finite() || !minimum.is_finite() {
            return Err("Open-Meteo temperatures must be finite numbers".into());
        }
        let text = format!(
            "{} {}° / {}°",
            weather_label(code),
            whole_degrees(maximum),
            whole_degrees(minimum)
        );
        if forecasts.insert(date, text).is_some() {
            return Err(format!("Open-Meteo returned duplicate date {date_text}").into());
        }
    }
    Ok(forecasts)
}

/// Rain chance and sunrise/sunset per date. These arrays are optional in the
/// response; a day with any of them missing or null has no entry.
pub fn parse_sky_response(input: &str) -> AppResult<HashMap<CalendarDate, DaySky>> {
    let mut root = into_object(json::parse(input)?, "weather response")?;
    let mut daily = into_object(take(&mut root, "daily")?, "daily")?;
    let dates = array(take(&mut daily, "time")?, "daily.time")?;
    let (Some(rains), Some(sunrises), Some(sunsets)) = (
        daily.remove("precipitation_probability_max"),
        daily.remove("sunrise"),
        daily.remove("sunset"),
    ) else {
        return Ok(HashMap::new());
    };
    let rains = array(rains, "daily.precipitation_probability_max")?;
    let sunrises = array(sunrises, "daily.sunrise")?;
    let sunsets = array(sunsets, "daily.sunset")?;
    if dates.len() != rains.len() || dates.len() != sunrises.len() || dates.len() != sunsets.len() {
        return Err("Open-Meteo daily arrays have inconsistent lengths".into());
    }
    // "2026-12-16T06:43" -> (6, 43)
    let clock_time = |value: &JsonValue, field: &str| -> AppResult<Option<(u8, u8)>> {
        match value {
            JsonValue::Null => Ok(None),
            value => {
                let text = string(value.clone(), field)?;
                let time = text
                    .split_once('T')
                    .map(|(_, time)| time)
                    .ok_or_else(|| format!("{field}: '{text}' is not a local date-time"))?;
                Ok(Some(
                    crate::data::parse_hour_minute(time)
                        .map_err(|message| format!("{field}: {message}"))?,
                ))
            }
        }
    };
    let mut skies = HashMap::with_capacity(dates.len());
    for index in 0..dates.len() {
        let date_text = string(dates[index].clone(), "daily.time[]")?;
        let date = CalendarDate::parse(&date_text)
            .map_err(|message| format!("Open-Meteo date: {message}"))?;
        let (Some(sunrise), Some(sunset)) = (
            clock_time(&sunrises[index], "daily.sunrise[]")?,
            clock_time(&sunsets[index], "daily.sunset[]")?,
        ) else {
            continue;
        };
        let rain = match &rains[index] {
            JsonValue::Null => None,
            value => Some(
                number(value.clone(), "daily.precipitation_probability_max[]")?
                    .parse::<f64>()
                    .ok()
                    .filter(|rain| (0.0..=100.0).contains(rain))
                    .ok_or("Open-Meteo precipitation probability must be 0..100")?
                    .round() as u8,
            ),
        };
        skies.insert(
            date,
            DaySky {
                rain,
                sunrise,
                sunset,
            },
        );
    }
    Ok(skies)
}

/// Rounds to whole degrees without printing "-0" for values like -0.4.
fn whole_degrees(value: f64) -> i64 {
    let rounded = value.round() as i64;
    if rounded == 0 {
        0
    } else {
        rounded
    }
}

fn weather_label(code: u16) -> &'static str {
    match code {
        0 | 1 => "晴れ",
        2 => "晴れ時々くもり",
        3 => "くもり",
        45 | 48 => "霧",
        51..=57 => "霧雨",
        61..=67 => "雨",
        71..=77 | 85 | 86 => "雪",
        80..=82 => "にわか雨",
        95..=99 => "雷雨",
        _ => "天気不明",
    }
}

/// Top stories first, then the category feeds taken in turns, without
/// duplicates, up to `limit` headlines.
pub fn combine_headlines(top: &[String], categories: &[Vec<String>], limit: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut combined = Vec::with_capacity(limit);
    let mut push = |headline: &String, combined: &mut Vec<String>| {
        if combined.len() < limit && seen.insert(headline.clone()) {
            combined.push(headline.clone());
        }
    };
    for headline in top {
        push(headline, &mut combined);
    }
    let longest = categories.iter().map(Vec::len).max().unwrap_or(0);
    for index in 0..longest {
        for feed in categories {
            if let Some(headline) = feed.get(index) {
                push(headline, &mut combined);
            }
        }
    }
    combined
}

pub fn merge_and_write(
    weather_response: &str,
    headlines: &[String],
    calendar_events: Option<&HashMap<CalendarDate, Vec<String>>>,
    output_path: &Path,
    today: CalendarDate,
    generated_at: &str,
) -> AppResult<RefreshReport> {
    let forecasts = parse_weather_response(weather_response)?;
    let skies = parse_sky_response(weather_response)?;
    let existing = read_existing_days(output_path)?;
    let json = build_calendar_json(
        &forecasts,
        &skies,
        headlines,
        &existing,
        calendar_events,
        today,
        generated_at,
    );
    parse_data(&json).map_err(|error| format!("generated JSON v2 is invalid: {error}"))?;
    write_atomic(output_path, json.as_bytes())?;
    Ok(RefreshReport {
        weather_days: forecasts.len(),
        news_items: headlines.len(),
        calendar_events: calendar_events.map(|days| days.values().map(Vec::len).sum()),
    })
}

/// Events and weather already stored per date, kept across refreshes.
struct ExistingDay {
    events: Vec<String>,
    weather: Option<String>,
    sky: Option<DaySky>,
}

fn read_existing_days(path: &Path) -> AppResult<HashMap<CalendarDate, ExistingDay>> {
    let input = match fs::read_to_string(path) {
        Ok(input) => input,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display()).into()),
    };
    let calendar = parse_data(&input)?;
    Ok(calendar
        .days
        .into_iter()
        .map(|day| {
            (
                day.date,
                ExistingDay {
                    events: day.events,
                    weather: day.weather,
                    sky: day.sky,
                },
            )
        })
        .collect())
}

fn build_calendar_json(
    forecasts: &HashMap<CalendarDate, String>,
    skies: &HashMap<CalendarDate, DaySky>,
    headlines: &[String],
    existing: &HashMap<CalendarDate, ExistingDay>,
    calendar_events: Option<&HashMap<CalendarDate, Vec<String>>>,
    today: CalendarDate,
    generated_at: &str,
) -> String {
    let days = current_three_weeks(today)
        .into_iter()
        .take(DISPLAY_DAYS as usize)
        .enumerate()
        .map(|(index, date)| {
            let previous = existing.get(&date);
            // Past days keep the forecast they had; the API only covers today on.
            let weather = if index >= WEATHER_DAYS {
                None
            } else if date < today {
                previous.and_then(|day| day.weather.as_ref())
            } else {
                forecasts.get(&date)
            }
            .map(|text| quote(text))
            .unwrap_or_else(|| "null".to_owned());
            let sky = if index >= WEATHER_DAYS {
                None
            } else if date < today {
                previous.and_then(|day| day.sky)
            } else {
                skies.get(&date).copied()
            }
            .map(|sky| format!(",\"sky\":{}", sky.to_json()))
            .unwrap_or_default();
            // A read calendar is the whole truth for the days on screen;
            // without one, the events already in the file stay.
            let events = match calendar_events {
                Some(calendar) => calendar.get(&date).map(Vec::as_slice),
                None => previous.map(|day| day.events.as_slice()),
            }
            .unwrap_or(&[])
            .iter()
            .map(|event| quote(event))
            .collect::<Vec<_>>()
            .join(",");
            format!(
                "{{\"date\":{},\"weather\":{},\"events\":[{}]{}}}",
                quote(&date.iso_label()),
                weather,
                events,
                sky
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let news = headlines
        .iter()
        .map(|headline| quote(headline))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"schema_version\":2,\"generated_at\":{},\"stale_after_seconds\":{STALE_AFTER_SECONDS},\"weather_attribution\":{},\"days\":[{}],\"news\":[{}]}}",
        quote(generated_at),
        quote(WEATHER_ATTRIBUTION),
        days,
        news
    )
}

fn write_atomic(path: &Path, contents: &[u8]) -> AppResult<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| "dashboard-data.json".into());
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary =
        path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce));
    let write_result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(contents)?;
        file.flush()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", temporary.display()).into());
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot replace {}: {error}", path.display()).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{combine_headlines, merge_and_write, parse_settings, parse_weather_response};
    use crate::calendar::CalendarDate;
    use crate::data::parse_data;
    use crate::data::rss::parse_nhk_rss;
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    const WEATHER_FIXTURE: &str = include_str!("../../tests/fixtures/open-meteo-daily.json");
    const NEWS_FIXTURE: &str = include_str!("../../tests/fixtures/nhk-news-rss.xml");

    fn temporary_path(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "wallpaper-dashboard-refresh-{}-{label}-{nonce}.json",
            std::process::id()
        ))
    }

    #[test]
    fn parses_weather_fixture() {
        let weather = parse_weather_response(WEATHER_FIXTURE).unwrap();
        let today = CalendarDate {
            year: 2026,
            month: 12,
            day: 15,
        };
        assert_eq!(
            weather.get(&today).map(String::as_str),
            Some("晴れ 9° / 2°")
        );
        assert_eq!(weather.len(), 2);
    }

    #[test]
    fn sky_fields_round_trip_through_the_generated_json() {
        let response = r#"{"daily":{"time":["2026-12-16","2026-12-17"],
            "weather_code":[0,61],"temperature_2m_max":[9,8],"temperature_2m_min":[2,4],
            "precipitation_probability_max":[22,null],
            "sunrise":["2026-12-16T06:43","2026-12-17T06:44"],
            "sunset":["2026-12-16T16:29",null]}}"#;
        let path = temporary_path("sky");
        let today = CalendarDate {
            year: 2026,
            month: 12,
            day: 16,
        };
        merge_and_write(response, &[], None, &path, today, "2026-12-16T00:00:00Z").unwrap();
        let data = parse_data(&fs::read_to_string(&path).unwrap()).unwrap();
        let _ = fs::remove_file(&path);
        let sky = |day: u8| {
            data.days
                .iter()
                .find(|entry| entry.date.day == day && entry.date.month == 12)
                .and_then(|entry| entry.sky)
        };
        assert_eq!(
            sky(16),
            Some(crate::data::DaySky {
                rain: Some(22),
                sunrise: (6, 43),
                sunset: (16, 29)
            })
        );
        assert_eq!(
            sky(17),
            None,
            "a missing sunset leaves the day without sky data"
        );
    }

    #[test]
    fn null_forecast_days_are_skipped_and_negative_zero_is_not_shown() {
        let response = r#"{"daily":{"time":["2026-12-29","2026-12-30","2026-12-31"],
            "weather_code":[85,1,null],"temperature_2m_max":[4.4,9.5,null],
            "temperature_2m_min":[-0.4,-1.6,null]}}"#;
        let weather = parse_weather_response(response).unwrap();
        assert_eq!(weather.len(), 2);
        let date = |day| CalendarDate {
            year: 2026,
            month: 12,
            day,
        };
        assert_eq!(weather[&date(29)], "雪 4° / 0°");
        assert_eq!(weather[&date(30)], "晴れ 10° / -2°");
        assert!(!weather.contains_key(&date(31)));
    }

    #[test]
    fn settings_require_valid_coordinates_and_timezone() {
        let settings =
            parse_settings("latitude=35.6812\nlongitude=139.7671\ntimezone=Asia/Tokyo\n").unwrap();
        assert_eq!(settings.latitude, 35.6812);
        assert_eq!(settings.timezone, "Asia/Tokyo");
        assert!(parse_settings("latitude=\nlongitude=139\ntimezone=Asia/Tokyo\n").is_err());
        assert!(parse_settings("latitude=91\nlongitude=0\ntimezone=Asia/Tokyo\n").is_err());
    }

    #[test]
    fn settings_accept_several_https_calendar_addresses() {
        let base = "latitude=35.6812\nlongitude=139.7671\ntimezone=Asia/Tokyo\n";
        let settings = parse_settings(&format!(
            "{base}calendar_ics_url=https://example.com/a.ics\ncalendar_ics_url=https://example.com/b.ics\n"
        ))
        .unwrap();
        assert_eq!(
            settings.calendar_urls,
            vec!["https://example.com/a.ics", "https://example.com/b.ics"]
        );
        assert!(parse_settings(base).unwrap().calendar_urls.is_empty());
        // No news_feed line: the NHK feeds; any line replaces them all.
        assert_eq!(parse_settings(base).unwrap().news_feeds.len(), 5);
        let custom =
            parse_settings(&format!("{base}news_feed=https://example.com/rss.xml\n")).unwrap();
        assert_eq!(custom.news_feeds, vec!["https://example.com/rss.xml"]);
        assert!(parse_settings(&format!("{base}news_feed=ftp://example.com/rss\n")).is_err());
        assert!(parse_settings(&format!(
            "{base}calendar_ics_url=http://example.com/a.ics\n"
        ))
        .is_err());
    }

    #[test]
    fn a_read_calendar_replaces_the_events_on_screen() {
        let path = temporary_path("calendar");
        fs::write(
            &path,
            include_str!("../../examples/calendar-dashboard-data-v2.json"),
        )
        .unwrap();
        let today = CalendarDate {
            year: 2026,
            month: 12,
            day: 15,
        };
        let mut events = HashMap::new();
        events.insert(today, vec!["10:00 カレンダーの予定".to_owned()]);
        let report = merge_and_write(
            WEATHER_FIXTURE,
            &[],
            Some(&events),
            &path,
            today,
            "2026-12-15T00:00:00Z",
        )
        .unwrap();
        let calendar = parse_data(&fs::read_to_string(&path).unwrap()).unwrap();
        let _ = fs::remove_file(&path);
        let events_on = |date: CalendarDate| {
            calendar
                .days
                .iter()
                .find(|day| day.date == date)
                .unwrap()
                .events
                .clone()
        };
        assert_eq!(events_on(today), vec!["10:00 カレンダーの予定"]);
        // The example had an event on 12/14; the calendar has none there.
        assert!(events_on(today.add_days(-1)).is_empty());
        assert_eq!(report.calendar_events, Some(1));
    }

    #[test]
    fn merge_preserves_events_adds_attribution_and_leaves_out_forecast_gap() {
        let path = temporary_path("merge");
        fs::write(
            &path,
            include_str!("../../examples/calendar-dashboard-data-v2.json"),
        )
        .unwrap();
        let today = CalendarDate {
            year: 2026,
            month: 12,
            day: 15,
        };
        let headlines = parse_nhk_rss(NEWS_FIXTURE).unwrap();
        let report = merge_and_write(
            WEATHER_FIXTURE,
            &headlines,
            None,
            &path,
            today,
            "2026-12-15T00:00:00Z",
        )
        .unwrap();
        let output = fs::read_to_string(&path).unwrap();
        let calendar = parse_data(&output).unwrap();
        let today_data = calendar.days.iter().find(|day| day.date == today).unwrap();
        assert_eq!(today_data.weather.as_deref(), Some("晴れ 9° / 2°"));
        assert_eq!(
            today_data.events,
            vec![
                "09:30 定例ミーティング",
                "14:00 設計レビュー",
                "18:30 買い物"
            ]
        );
        assert!(calendar.weather_attribution.unwrap().contains("Open-Meteo"));
        assert_eq!(calendar.news, headlines);
        let forecast_gap = today.add_days(2);
        assert!(calendar
            .days
            .iter()
            .find(|day| day.date == forecast_gap)
            .unwrap()
            .weather
            .is_none());
        assert_eq!(report.weather_days, 2);
        assert_eq!(report.news_items, headlines.len());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn headlines_start_with_top_stories_then_alternate_categories() {
        let owned = |values: &[&str]| {
            values
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
        };
        let combined = combine_headlines(
            &owned(&["主要1", "主要2"]),
            &[
                owned(&["社会1", "主要1", "社会2"]),
                owned(&["政治1", "政治2"]),
            ],
            6,
        );
        assert_eq!(
            combined,
            owned(&["主要1", "主要2", "社会1", "政治1", "政治2", "社会2"])
        );
        assert_eq!(combine_headlines(&combined, &[], 3).len(), 3);
    }

    #[test]
    fn past_days_keep_weather_and_the_third_week_has_none() {
        let path = temporary_path("window");
        let date = |month, day| CalendarDate {
            year: 2026,
            month,
            day,
        };
        let weather = |days: &[&str]| {
            let count = days.len();
            format!(
                r#"{{"daily":{{"time":[{}],"weather_code":[{}],"temperature_2m_max":[{}],"temperature_2m_min":[{}]}}}}"#,
                days.iter()
                    .map(|day| format!("\"{day}\""))
                    .collect::<Vec<_>>()
                    .join(","),
                vec!["0"; count].join(","),
                vec!["10"; count].join(","),
                vec!["2"; count].join(",")
            )
        };
        let news = ["見出し".to_owned()];
        merge_and_write(
            &weather(&["2026-12-14", "2026-12-27"]),
            &news,
            None,
            &path,
            date(12, 14),
            "2026-12-14T00:00:00Z",
        )
        .unwrap();
        merge_and_write(
            &weather(&["2026-12-16"]),
            &news,
            None,
            &path,
            date(12, 16),
            "2026-12-16T00:00:00Z",
        )
        .unwrap();
        let calendar = parse_data(&fs::read_to_string(&path).unwrap()).unwrap();
        let weather_on = |target| {
            calendar
                .days
                .iter()
                .find(|day| day.date == target)
                .and_then(|day| day.weather.clone())
        };
        assert_eq!(calendar.days[0].date, date(12, 13), "weeks start on Sunday");
        assert_eq!(weather_on(date(12, 14)).as_deref(), Some("晴れ 10° / 2°"));
        assert_eq!(weather_on(date(12, 16)).as_deref(), Some("晴れ 10° / 2°"));
        assert_eq!(
            weather_on(date(12, 27)),
            None,
            "third week shows no forecast"
        );
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn failed_response_does_not_replace_existing_data() {
        let path = temporary_path("failure");
        let previous = include_str!("../../examples/calendar-dashboard-data-v2.json");
        fs::write(&path, previous).unwrap();
        let result = merge_and_write(
            "{",
            &["見出し".to_owned()],
            None,
            &path,
            CalendarDate {
                year: 2026,
                month: 12,
                day: 15,
            },
            "2026-12-15T00:00:00Z",
        );
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), previous);
        fs::remove_file(path).unwrap();
    }
}
