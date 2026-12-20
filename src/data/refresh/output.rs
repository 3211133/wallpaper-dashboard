use super::weather::{parse_sky_response, parse_weather_response};
use super::RefreshReport;
use crate::calendar::{current_three_weeks, CalendarDate};
use crate::data::json::quote;
use crate::data::{parse_data, DaySky};
use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

type AppResult<T> = Result<T, Box<dyn Error>>;

const DISPLAY_DAYS: i32 = 21;
/// Weather is shown for this week and next week only; the week after is
/// too far out for a useful forecast.
const WEATHER_DAYS: usize = 14;
const STALE_AFTER_SECONDS: u32 = 129_600;
const WEATHER_ATTRIBUTION: &str =
    "Weather: Open-Meteo (CC BY 4.0) https://open-meteo.com/en/license";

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
