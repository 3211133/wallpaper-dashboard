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

/// What one source contributes to the next file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update<T> {
    /// Turned off in `data-sources.ini`: the file holds none of it.
    Off,
    /// Could not be read this time: what the file already had stays.
    Keep,
    New(T),
}

impl<T> Update<T> {
    pub fn map_new<U>(self, change: impl FnOnce(T) -> U) -> Update<U> {
        match self {
            Update::Off => Update::Off,
            Update::Keep => Update::Keep,
            Update::New(value) => Update::New(change(value)),
        }
    }
}

pub fn merge_and_write(
    weather_response: Update<&str>,
    headlines: Update<&[String]>,
    calendar_events: Option<&HashMap<CalendarDate, Vec<String>>>,
    output_path: &Path,
    today: CalendarDate,
    generated_at: &str,
) -> AppResult<RefreshReport> {
    let weather = match weather_response {
        Update::New(response) => Update::New((
            parse_weather_response(response)?,
            parse_sky_response(response)?,
        )),
        Update::Keep => Update::Keep,
        Update::Off => Update::Off,
    };
    let existing = read_existing(output_path)?;
    // The age shown on screen is that of the oldest part: a source that
    // kept its previous data keeps the previous time too.
    let generated_at = match (&existing.generated_at, &weather, &headlines) {
        (Some(previous), Update::Keep, _) | (Some(previous), _, Update::Keep) => previous.as_str(),
        _ => generated_at,
    };
    let news_items = match headlines {
        Update::New(headlines) => Some(headlines.len()),
        _ => None,
    };
    let headlines = match headlines {
        Update::New(headlines) => headlines,
        Update::Keep => existing.news.as_slice(),
        Update::Off => &[],
    };
    let json = build_calendar_json(
        &weather,
        headlines,
        &existing.days,
        calendar_events,
        today,
        generated_at,
    );
    parse_data(&json).map_err(|error| format!("generated JSON v2 is invalid: {error}"))?;
    write_atomic(output_path, json.as_bytes())?;
    Ok(RefreshReport {
        weather_days: match &weather {
            Update::New((forecasts, _)) => Some(forecasts.len()),
            _ => None,
        },
        news_items,
        calendar_events: calendar_events.map(|days| days.values().map(Vec::len).sum()),
    })
}

/// What the file already holds, kept across refreshes where a source has
/// nothing new.
struct Existing {
    days: HashMap<CalendarDate, ExistingDay>,
    news: Vec<String>,
    generated_at: Option<String>,
}

/// Events and weather already stored per date.
struct ExistingDay {
    events: Vec<String>,
    weather: Option<String>,
    sky: Option<DaySky>,
}

fn read_existing(path: &Path) -> AppResult<Existing> {
    let input = match fs::read_to_string(path) {
        Ok(input) => input,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Existing {
                days: HashMap::new(),
                news: Vec::new(),
                generated_at: None,
            })
        }
        Err(error) => return Err(format!("cannot read {}: {error}", path.display()).into()),
    };
    let calendar = parse_data(&input)?;
    let days = calendar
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
        .collect();
    Ok(Existing {
        days,
        news: calendar.news,
        generated_at: Some(calendar.generated_at),
    })
}

type Forecast = (HashMap<CalendarDate, String>, HashMap<CalendarDate, DaySky>);

fn build_calendar_json(
    weather: &Update<Forecast>,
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
            // Past days keep the forecast they had; the API only covers
            // today on. Without a new forecast every day keeps its own.
            let fresh = match weather {
                Update::New(forecast) if index < WEATHER_DAYS && date >= today => Some(forecast),
                _ => None,
            };
            let kept = index < WEATHER_DAYS && !matches!(weather, Update::Off);
            let day_weather = match fresh {
                Some((forecasts, _)) => forecasts.get(&date),
                None if kept => previous.and_then(|day| day.weather.as_ref()),
                None => None,
            }
            .map(|text| quote(text))
            .unwrap_or_else(|| "null".to_owned());
            let sky = match fresh {
                Some((_, skies)) => skies.get(&date).copied(),
                None if kept => previous.and_then(|day| day.sky),
                None => None,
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
                day_weather,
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
    // The forecast's license asks for credit only where it is shown.
    let attribution = if matches!(weather, Update::Off) {
        String::new()
    } else {
        format!(",\"weather_attribution\":{}", quote(WEATHER_ATTRIBUTION))
    };
    format!(
        "{{\"schema_version\":2,\"generated_at\":{},\"stale_after_seconds\":{STALE_AFTER_SECONDS}{attribution},\"days\":[{}],\"news\":[{}]}}",
        quote(generated_at),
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
