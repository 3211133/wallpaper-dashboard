use super::news::combine_headlines;
use super::output::{merge_and_write, Update};
use super::settings::parse_settings;
use super::weather::parse_weather_response;
use crate::calendar::CalendarDate;
use crate::data::parse_data;
use crate::data::rss::parse_nhk_rss;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const WEATHER_FIXTURE: &str = include_str!("../../../tests/fixtures/open-meteo-daily.json");
const NEWS_FIXTURE: &str = include_str!("../../../tests/fixtures/nhk-news-rss.xml");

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
    merge_and_write(
        Update::New(response),
        Update::New(&[]),
        None,
        &path,
        today,
        "2026-12-16T00:00:00Z",
        129_600,
    )
    .unwrap();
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
    assert_eq!(settings.weather.unwrap().latitude, 35.6812);
    assert_eq!(settings.timezone, "Asia/Tokyo");
    let with_bom =
        parse_settings("\u{feff}latitude=35.6812\nlongitude=139.7671\ntimezone=Asia/Tokyo\n")
            .unwrap();
    assert_eq!(with_bom.weather.unwrap().latitude, 35.6812);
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
    let custom = parse_settings(&format!("{base}news_feed=https://example.com/rss.xml\n")).unwrap();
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
        include_str!("../../../examples/calendar-dashboard-data-v2.json"),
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
        Update::New(WEATHER_FIXTURE),
        Update::New(&[]),
        Some(&events),
        &path,
        today,
        "2026-12-15T00:00:00Z",
        129_600,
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
        include_str!("../../../examples/calendar-dashboard-data-v2.json"),
    )
    .unwrap();
    let today = CalendarDate {
        year: 2026,
        month: 12,
        day: 15,
    };
    let headlines = parse_nhk_rss(NEWS_FIXTURE).unwrap();
    let report = merge_and_write(
        Update::New(WEATHER_FIXTURE),
        Update::New(&headlines),
        None,
        &path,
        today,
        "2026-12-15T00:00:00Z",
        129_600,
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
    assert_eq!(report.weather_days, Some(2));
    assert_eq!(report.news_items, Some(headlines.len()));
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
fn past_days_keep_weather_and_future_days_follow_the_new_forecast() {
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
        Update::New(weather(&["2026-12-14", "2026-12-27"]).as_str()),
        Update::New(&news),
        None,
        &path,
        date(12, 14),
        "2026-12-14T00:00:00Z",
        129_600,
    )
    .unwrap();
    merge_and_write(
        Update::New(weather(&["2026-12-16"]).as_str()),
        Update::New(&news),
        None,
        &path,
        date(12, 16),
        "2026-12-16T00:00:00Z",
        129_600,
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
        "a later day the new forecast leaves out has none"
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn failed_response_does_not_replace_existing_data() {
    let path = temporary_path("failure");
    let previous = include_str!("../../../examples/calendar-dashboard-data-v2.json");
    fs::write(&path, previous).unwrap();
    let result = merge_and_write(
        Update::New("{"),
        Update::New(&["見出し".to_owned()]),
        None,
        &path,
        CalendarDate {
            year: 2026,
            month: 12,
            day: 15,
        },
        "2026-12-15T00:00:00Z",
        129_600,
    );
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), previous);
    fs::remove_file(path).unwrap();
}

#[test]
fn weather_and_news_can_be_turned_off() {
    let settings = parse_settings("timezone=Asia/Tokyo\nweather=off\nnews=off\n").unwrap();
    assert_eq!(settings.weather, None);
    assert!(settings.news_feeds.is_empty());
    // Coordinates and feeds may stay in the file while their source is off.
    let settings = parse_settings(
        "latitude=35\nlongitude=139\ntimezone=Asia/Tokyo\nweather=off\nnews=off\nnews_feed=https://example.com/rss.xml\n",
    )
    .unwrap();
    assert_eq!(settings.weather, None);
    assert!(settings.news_feeds.is_empty());
    // On by default, and coordinates are needed only while weather is on.
    assert!(parse_settings("timezone=Asia/Tokyo\n").is_err());
    assert!(parse_settings("timezone=Asia/Tokyo\nweather=on\n").is_err());
    assert!(parse_settings("timezone=Asia/Tokyo\nweather=no\n").is_err());
}

#[test]
fn sources_turned_off_leave_nothing_and_failed_ones_keep_the_file() {
    let path = temporary_path("optional");
    let previous = include_str!("../../../examples/calendar-dashboard-data-v2.json");
    fs::write(&path, previous).unwrap();
    let before = parse_data(previous).unwrap();
    let today = CalendarDate {
        year: 2026,
        month: 12,
        day: 15,
    };
    let weather_on = |calendar: &crate::data::CalendarSnapshot| {
        calendar
            .days
            .iter()
            .find(|day| day.date == today)
            .unwrap()
            .weather
            .clone()
    };

    // Both failed: the forecast, headlines and time already in the file stay.
    let report = merge_and_write(
        Update::Keep,
        Update::Keep,
        None,
        &path,
        today,
        "2026-12-15T09:00:00Z",
        129_600,
    )
    .unwrap();
    let kept = fs::read_to_string(&path).unwrap();
    let calendar = parse_data(&kept).unwrap();
    assert_eq!(weather_on(&calendar), weather_on(&before));
    assert!(weather_on(&calendar).is_some());
    assert_eq!(calendar.news, before.news);
    assert_eq!(calendar.generated_at, before.generated_at);
    assert_eq!((report.weather_days, report.news_items), (None, None));
    let event_count = |calendar: &crate::data::CalendarSnapshot| {
        calendar
            .days
            .iter()
            .map(|day| day.events.len())
            .sum::<usize>()
    };
    let events_before = event_count(&calendar);
    assert!(events_before > 0);

    // Both off: no forecast, no headlines, no credit for the forecast; the
    // events stay.
    merge_and_write(
        Update::Off,
        Update::Off,
        None,
        &path,
        today,
        "2026-12-15T10:00:00Z",
        129_600,
    )
    .unwrap();
    let calendar = parse_data(&fs::read_to_string(&path).unwrap()).unwrap();
    let _ = fs::remove_file(&path);
    assert!(calendar.days.iter().all(|day| day.weather.is_none()));
    assert!(calendar.news.is_empty());
    assert_eq!(calendar.weather_attribution, None);
    assert_eq!(calendar.generated_at, "2026-12-15T10:00:00Z");
    assert_eq!(event_count(&calendar), events_before);
}

#[test]
fn temperature_unit_and_staleness_can_be_set() {
    let base = "latitude=35\nlongitude=139\ntimezone=Asia/Tokyo\n";
    let settings = parse_settings(base).unwrap();
    assert_eq!(
        (settings.temperature_unit, settings.stale_after_hours),
        ("celsius", 36)
    );
    let settings = parse_settings(&format!(
        "{base}temperature_unit=fahrenheit\nstale_after_hours=6\n"
    ))
    .unwrap();
    assert_eq!(
        (settings.temperature_unit, settings.stale_after_hours),
        ("fahrenheit", 6)
    );
    assert!(parse_settings(&format!("{base}temperature_unit=kelvin\n")).is_err());
    assert!(parse_settings(&format!("{base}stale_after_hours=0\n")).is_err());
}
