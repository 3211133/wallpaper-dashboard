use super::settings::DataSourceSettings;
use crate::calendar::CalendarDate;
use crate::data::json::{self, array, into_object, number, string, take, JsonValue};
use crate::data::DaySky;
use std::collections::HashMap;
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const FORECAST_DAYS: usize = 16;

pub(super) fn weather_url(settings: &DataSourceSettings) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&daily={}&forecast_days={FORECAST_DAYS}&timezone={}&temperature_unit=celsius",
        settings.latitude,
        settings.longitude,
        super::fetch::url_encode(
            "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset"
        ),
        super::fetch::url_encode(&settings.timezone),
    )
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
