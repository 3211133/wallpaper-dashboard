//! `refresh-data`: fetches weather, news and calendars and writes JSON v2.
//! Each source is optional and stands on its own: one that is turned off
//! is never contacted, and one that fails keeps what the file already had
//! while the others still update. A source the layout does not show is
//! treated as turned off: it is not contacted and the file holds none of it.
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

use crate::calendar::{data_window, CalendarDate};
use crate::clock::{local_utc_offset_minutes, now_local, now_utc_timestamp};
use crate::data::ical::{self, TimeContext};
use crate::data::rss::parse_nhk_rss;
use crate::data::MAX_NEWS_ITEMS;
use crate::layout::needs::Needs;
use crate::logging::Logger;
use fetch::curl_get;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use news::combine_headlines;
use output::{merge_and_write, Update};
use settings::{read_settings, DataSourceSettings};
use weather::{parse_sky_response, parse_weather_response, weather_url};

type AppResult<T> = Result<T, Box<dyn Error>>;

pub const DEFAULT_CONFIG: &str = "data-sources.ini";
pub const DEFAULT_OUTPUT: &str = "data/calendar-dashboard-data-v2.json";
pub const DEFAULT_SCHEDULE_TIME: &str = "06:00";
const MAX_API_RESPONSE_BYTES: usize = 1_048_576;
/// A calendar export holds every past event too, so it can be large.
const MAX_CALENDAR_BYTES: usize = 16 * 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshReport {
    /// `None` when weather is off or could not be read.
    pub weather_days: Option<usize>,
    /// `None` when news is off or could not be read.
    pub news_items: Option<usize>,
    /// Event lines written from the calendars, or `None` when no calendar is
    /// configured or reading one failed (the previous events were kept).
    pub calendar_events: Option<usize>,
}

/// `needs` is what the layout shows; `None` (the layout could not be read)
/// fetches every source that is on.
pub fn refresh(
    config_path: &Path,
    output_path: &Path,
    needs: Option<&Needs>,
    logger: &mut Logger,
) -> AppResult<RefreshReport> {
    let mut settings = read_settings(config_path)?;
    let (mut weather_off, mut news_off) = ("weather=off", "news=off");
    if let Some(needs) = needs {
        if !needs.weather && settings.weather.take().is_some() {
            weather_off = "not in the layout";
        }
        if !needs.news && !settings.news_feeds.is_empty() {
            settings.news_feeds.clear();
            news_off = "not in the layout";
        }
        if !needs.calendar && !settings.calendar_urls.is_empty() {
            settings.calendar_urls.clear();
            logger.debug("calendar.fetch.skipped", "not in the layout")?;
        }
    }
    let mut failures = Vec::new();

    let weather_response = match settings.weather {
        None => {
            logger.debug("weather.fetch.skipped", weather_off)?;
            None
        }
        Some(location) => {
            logger.debug("weather.fetch.started", "source=open-meteo")?;
            match fetch_weather(&weather_url(
                location,
                &settings.timezone,
                settings.temperature_unit,
            )) {
                Ok((response, days)) => {
                    logger.debug("weather.fetch.completed", &format!("days={days}"))?;
                    Some(Ok(response))
                }
                Err(error) => {
                    logger.error(
                        "weather.fetch.failed",
                        &format!("kept_previous_weather=true error={error}"),
                    )?;
                    failures.push(format!("weather: {error}"));
                    Some(Err(()))
                }
            }
        }
    };

    let headlines = match settings.news_feeds.split_first() {
        None => {
            logger.debug("news.fetch.skipped", news_off)?;
            None
        }
        Some((main_feed, other_feeds)) => match read_news(main_feed, other_feeds, logger) {
            Ok(headlines) => Some(Ok(headlines)),
            Err(error) => {
                logger.error(
                    "news.fetch.failed",
                    &format!("kept_previous_news=true error={error}"),
                )?;
                failures.push(format!("news: {error}"));
                Some(Err(()))
            }
        },
    };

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
                failures.push(format!("calendar: {error}"));
                None
            }
        }
    };
    let report = merge_and_write(
        update(&weather_response).map_new(String::as_str),
        update(&headlines).map_new(Vec::as_slice),
        calendar_events.as_ref(),
        output_path,
        today,
        &now_utc_timestamp(),
        settings.stale_after_hours * 3_600,
    )?;
    // The file is written with what could be read; the run still fails so
    // the task history shows that something stayed old.
    if !failures.is_empty() {
        return Err(format!(
            "kept the previous data for what failed ({})",
            failures.join("; ")
        )
        .into());
    }
    Ok(report)
}

/// `None` is a source turned off, `Err` one that failed.
fn update<T>(result: &Option<Result<T, ()>>) -> Update<&T> {
    match result {
        None => Update::Off,
        Some(Err(())) => Update::Keep,
        Some(Ok(value)) => Update::New(value),
    }
}

/// The forecast response, checked before it is used; and its day count.
fn fetch_weather(url: &str) -> AppResult<(String, usize)> {
    let response = curl_get(url, MAX_API_RESPONSE_BYTES)?;
    let days = parse_weather_response(&response)?.len();
    parse_sky_response(&response)?;
    Ok((response, days))
}

/// Headlines from the main feed, topped up from the others. Fails only when
/// the main feed cannot be read.
fn read_news(
    main_feed: &str,
    other_feeds: &[String],
    logger: &mut Logger,
) -> AppResult<Vec<String>> {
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
    Ok(headlines)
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
    let window = data_window(today);
    let context = TimeContext {
        local_offset_minutes: local_utc_offset_minutes(),
        local_timezone: settings.timezone.clone(),
    };
    let (events, report) =
        ical::events_by_day(&feeds, window[0], window[window.len() - 1], &context)?;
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
