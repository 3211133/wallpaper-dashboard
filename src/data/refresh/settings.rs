use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;

/// News feeds used when `data-sources.ini` names none: NHK top stories,
/// then society, politics, economy and international.
const DEFAULT_NEWS_FEEDS: [&str; 5] = [
    "https://news.web.nhk/n-data/conf/na/rss/cat0.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat1.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat4.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat5.xml",
    "https://news.web.nhk/n-data/conf/na/rss/cat6.xml",
];

/// Where the forecast is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataSourceSettings {
    /// `None` when `weather=off`: no forecast is fetched.
    pub weather: Option<Location>,
    pub timezone: String,
    /// Secret iCal addresses (e.g. Google Calendar). Empty: events are kept
    /// as they are in the output file.
    pub calendar_urls: Vec<String>,
    /// `fahrenheit` or `celsius` (the default).
    pub temperature_unit: &'static str,
    /// Hours after a refresh from which the screen calls the data old.
    pub stale_after_hours: u32,
    /// RSS 2.0 feeds, in order; empty when `news=off`. The first is
    /// required (without it the previous headlines stay); the rest top up
    /// the list and are skipped on failure.
    pub news_feeds: Vec<String>,
}

pub fn read_settings(path: &Path) -> AppResult<DataSourceSettings> {
    let input = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_settings(&input)
}

pub fn parse_settings(input: &str) -> AppResult<DataSourceSettings> {
    // PowerShell 5.1 writes UTF-8 with a BOM; it is not part of the first key.
    let input = input.trim_start_matches('\u{feff}');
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
        if !matches!(
            key,
            "latitude"
                | "longitude"
                | "timezone"
                | "weather"
                | "news"
                | "temperature_unit"
                | "stale_after_hours"
        ) {
            return Err(format!("unknown data source setting '{key}'").into());
        }
        if values.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(format!("duplicate data source setting '{key}'").into());
        }
    }

    let weather_on = switch(values.remove("weather"), "weather")?;
    let news_on = switch(values.remove("news"), "news")?;
    let weather = if weather_on {
        let latitude = values
            .remove("latitude")
            .ok_or("missing data source setting 'latitude' (or set weather=off)")?
            .parse::<f64>()?;
        let longitude = values
            .remove("longitude")
            .ok_or("missing data source setting 'longitude' (or set weather=off)")?
            .parse::<f64>()?;
        if !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude) {
            return Err("latitude must be between -90 and 90".into());
        }
        if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) {
            return Err("longitude must be between -180 and 180".into());
        }
        Some(Location {
            latitude,
            longitude,
        })
    } else {
        None
    };
    let timezone = values
        .remove("timezone")
        .ok_or("missing data source setting 'timezone'")?;
    if timezone.is_empty()
        || timezone.len() > 64
        || !timezone
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_/-+".contains(character))
    {
        return Err("timezone must be an IANA timezone such as Asia/Tokyo".into());
    }
    let temperature_unit = match values.remove("temperature_unit").as_deref() {
        None | Some("celsius") => "celsius",
        Some("fahrenheit") => "fahrenheit",
        Some(_) => return Err("temperature_unit must be celsius or fahrenheit".into()),
    };
    let stale_after_hours = match values.remove("stale_after_hours") {
        None => 36,
        Some(value) => match value.parse::<u32>() {
            Ok(hours) if (1..=720).contains(&hours) => hours,
            _ => return Err("stale_after_hours must be a whole number from 1 to 720".into()),
        },
    };
    let news_feeds = if !news_on {
        Vec::new()
    } else if news_feeds.is_empty() {
        DEFAULT_NEWS_FEEDS
            .iter()
            .map(|feed| (*feed).to_owned())
            .collect()
    } else {
        news_feeds
    };
    Ok(DataSourceSettings {
        weather,
        timezone,
        calendar_urls,
        temperature_unit,
        stale_after_hours,
        news_feeds,
    })
}

/// `on` (the default when the key is absent) or `off`.
fn switch(value: Option<String>, key: &str) -> AppResult<bool> {
    match value.as_deref() {
        None | Some("on") => Ok(true),
        Some("off") => Ok(false),
        Some(_) => Err(format!("data source setting '{key}' must be on or off").into()),
    }
}
