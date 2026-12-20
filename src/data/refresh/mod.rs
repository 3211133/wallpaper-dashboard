//! `refresh-data`: fetches weather, news and calendars and writes JSON v2.
//!
//! - `settings`: reads `data-sources.ini`.
//! - `fetch`: HTTPS requests through curl.exe.
//! - `weather`: Open-Meteo request and response parsing.
//! - `news`: merges the RSS headline lists.
//! - `output`: merges with the previous file and writes it atomically.

mod fetch;
mod news;
mod output;
mod settings;
mod weather;

use crate::calendar::{current_three_weeks, CalendarDate};
use crate::clock::{local_utc_offset_minutes, now_local, now_utc_timestamp};
use crate::data::ical::{self, TimeContext};
use crate::data::rss::parse_nhk_rss;
use crate::data::MAX_NEWS_ITEMS;
use crate::logging::Logger;
use fetch::curl_get;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use news::combine_headlines;
use output::merge_and_write;
use settings::{read_settings, DataSourceSettings};
use weather::{parse_weather_response, weather_url};

type AppResult<T> = Result<T, Box<dyn Error>>;

pub const DEFAULT_CONFIG: &str = "data-sources.ini";
pub const DEFAULT_OUTPUT: &str = "data/calendar-dashboard-data-v2.json";
pub const DEFAULT_SCHEDULE_TIME: &str = "06:00";
const MAX_API_RESPONSE_BYTES: usize = 1_048_576;
/// A calendar export holds every past event too, so it can be large.
const MAX_CALENDAR_BYTES: usize = 16 * 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshReport {
    pub weather_days: usize,
    pub news_items: usize,
    /// Event lines written from the calendars, or `None` when no calendar is
    /// configured or reading one failed (the previous events were kept).
    pub calendar_events: Option<usize>,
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

#[cfg(test)]
mod tests;
