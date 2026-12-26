//! Reads an iCalendar (.ics) feed, such as a Google Calendar secret address,
//! and turns it into the short event lines shown for each day.
//!
//! Only what calendar exports commonly use is supported: VEVENT with
//! DTSTART/DTEND/DURATION, RRULE (DAILY, WEEKLY, MONTHLY, YEARLY with
//! INTERVAL, COUNT, UNTIL, BYDAY, BYMONTHDAY, BYMONTH, WKST), EXDATE,
//! RECURRENCE-ID overrides and STATUS:CANCELLED. A recurring event whose rule
//! uses anything else is left out rather than shown on wrong days.

use crate::calendar::CalendarDate;
use std::collections::{HashMap, HashSet};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const MINUTES_PER_DAY: i64 = 1440;
// Same event count limit as JSON v2.
use crate::data::MAX_EVENTS_PER_DAY;
const MAX_EVENT_CHARS: usize = 180;
/// Stops a rule that never reaches the window (or never ends) from looping on.
const MAX_RECURRENCE_PERIODS: usize = 200_000;

/// What the caller knows about local time.
#[derive(Debug, Clone)]
pub struct TimeContext {
    /// Minutes east of UTC on this PC, e.g. 540 for Japan.
    pub local_offset_minutes: i64,
    /// The IANA name of the PC's zone from the settings (e.g. Asia/Tokyo).
    /// Times with this TZID are taken as local wall-clock time.
    pub local_timezone: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct IcalReport {
    pub shown: usize,
    pub skipped_unsupported: usize,
}

/// Event lines per date between `first` and `last` (inclusive), already
/// sorted (all-day first, then by time) and limited to five a day.
pub fn events_by_day(
    feeds: &[String],
    first: CalendarDate,
    last: CalendarDate,
    context: &TimeContext,
) -> AppResult<(HashMap<CalendarDate, Vec<String>>, IcalReport)> {
    let first_day = day_number(first);
    let last_day = day_number(last);
    let mut entries: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
    let mut report = IcalReport::default();
    for feed in feeds {
        let calendar = parse_calendar(feed)?;
        let instances = calendar.instances(first_day, last_day, context, &mut report);
        for instance in instances {
            instance.place(first_day, last_day, &mut entries, &mut report);
        }
    }

    let mut by_day = HashMap::new();
    for (day, mut lines) in entries {
        lines.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        let mut seen = HashSet::new();
        let lines: Vec<String> = lines
            .into_iter()
            .map(|(_, text)| text)
            .filter(|text| seen.insert(text.clone()))
            .take(MAX_EVENTS_PER_DAY)
            .collect();
        by_day.insert(date_from_number(day), lines);
    }
    Ok((by_day, report))
}

// ---------------------------------------------------------------------------
// Dates as day numbers (days since 1970-01-01) and times as minute numbers.

fn day_number(date: CalendarDate) -> i64 {
    days_from_civil(
        i64::from(date.year),
        i64::from(date.month),
        i64::from(date.day),
    )
}

pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (
        if month <= 2 {
            year_of_era + era * 400 + 1
        } else {
            year_of_era + era * 400
        },
        month,
        day,
    )
}

fn date_from_number(days: i64) -> CalendarDate {
    let (year, month, day) = civil_from_days(days);
    CalendarDate {
        year: year.clamp(1, 9999) as u16,
        month: month as u8,
        day: day as u8,
    }
}

/// 0 = Monday … 6 = Sunday. 1970-01-01 was a Thursday.
fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let next = if month == 12 {
        days_from_civil(year + 1, 1, 1)
    } else {
        days_from_civil(year, month + 1, 1)
    };
    next - days_from_civil(year, month, 1)
}

// ---------------------------------------------------------------------------
// Content lines.

struct Property {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Property {
    fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn unfold(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in input.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        if !raw.is_empty() {
            lines.push(raw.to_owned());
        }
    }
    lines
}

fn parse_property(line: &str) -> Option<Property> {
    let mut in_quotes = false;
    let mut colon = None;
    for (index, character) in line.char_indices() {
        match character {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                colon = Some(index);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|part| {
            let (key, value) = part.split_once('=')?;
            Some((
                key.trim().to_ascii_uppercase(),
                value.trim().trim_matches('"').to_owned(),
            ))
        })
        .collect();
    Some(Property {
        name,
        params,
        value: value.to_owned(),
    })
}

fn unescape_text(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            match characters.next() {
                Some('n' | 'N') => text.push(' '),
                Some(other) => text.push(other),
                None => {}
            }
        } else if character.is_control() {
            text.push(' ');
        } else {
            text.push(character);
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// Times.

#[derive(Debug, Clone, PartialEq)]
enum Zone {
    Utc,
    Floating,
    Named(String),
}

#[derive(Debug, Clone, PartialEq)]
enum When {
    Date(i64),
    /// Wall-clock minutes in `Zone`.
    Time(i64, Zone),
}

fn parse_date(text: &str) -> Option<i64> {
    if text.len() != 8 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year = text[0..4].parse::<i64>().ok()?;
    let month = text[4..6].parse::<i64>().ok()?;
    let day = text[6..8].parse::<i64>().ok()?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// "20261220", "20261220T093000" or "20261220T093000Z".
fn parse_when_value(text: &str, tzid: Option<&str>, date_only: bool) -> Option<When> {
    let text = text.trim();
    if date_only || text.len() == 8 {
        return parse_date(text.get(0..8)?).map(When::Date);
    }
    let (date, time) = text.split_once('T')?;
    let day = parse_date(date)?;
    let (time, utc) = match time.strip_suffix('Z') {
        Some(time) => (time, true),
        None => (time, false),
    };
    if time.len() < 4 || !time.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hour = time[0..2].parse::<i64>().ok()?;
    let minute = time[2..4].parse::<i64>().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    let zone = if utc {
        Zone::Utc
    } else if let Some(name) = tzid {
        Zone::Named(name.to_owned())
    } else {
        Zone::Floating
    };
    Some(When::Time(day * MINUTES_PER_DAY + hour * 60 + minute, zone))
}

fn parse_when(property: &Property) -> Option<When> {
    let date_only = property
        .param("VALUE")
        .is_some_and(|value| value.eq_ignore_ascii_case("DATE"));
    parse_when_value(&property.value, property.param("TZID"), date_only)
}

/// "P1D", "PT1H30M", "P2W", "P1DT2H"; seconds are ignored.
fn parse_duration_minutes(text: &str) -> Option<i64> {
    let text = text.trim();
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let text = text.strip_prefix('P')?;
    let mut total = 0i64;
    let mut number = String::new();
    let mut in_time = false;
    for character in text.chars() {
        match character {
            'T' => in_time = true,
            '0'..='9' => number.push(character),
            unit => {
                let value = number.parse::<i64>().ok()?;
                number.clear();
                total += match (unit, in_time) {
                    ('W', false) => value * 7 * MINUTES_PER_DAY,
                    ('D', false) => value * MINUTES_PER_DAY,
                    ('H', true) => value * 60,
                    ('M', true) => value,
                    ('S', true) => 0,
                    _ => return None,
                };
            }
        }
    }
    number.is_empty().then_some(sign * total)
}

/// A VTIMEZONE: offsets that take effect on yearly transitions.
#[derive(Debug, Clone, Default)]
struct TimeZoneRules {
    transitions: Vec<Transition>,
}

#[derive(Debug, Clone)]
struct Transition {
    /// Wall-clock minutes of the first transition.
    start: i64,
    offset_to: i64,
    /// (month, weekday ordinal, weekday) for FREQ=YEARLY rules, or a fixed
    /// day of the month.
    yearly: Option<(i64, YearlyDay)>,
}

#[derive(Debug, Clone, Copy)]
enum YearlyDay {
    Weekday { ordinal: i64, weekday: i64 },
    MonthDay(i64),
}

impl TimeZoneRules {
    /// Offset in effect at a wall-clock minute of this zone.
    fn offset_at(&self, wall: i64) -> Option<i64> {
        let (year, _, _) = civil_from_days(wall.div_euclid(MINUTES_PER_DAY));
        let mut best: Option<(i64, i64)> = None;
        for transition in &self.transitions {
            let time_of_day = transition.start.rem_euclid(MINUTES_PER_DAY);
            let candidates: Vec<i64> = match transition.yearly {
                Some((month, day)) => [year - 1, year]
                    .iter()
                    .filter_map(|&candidate_year| {
                        let day = match day {
                            YearlyDay::Weekday { ordinal, weekday } => {
                                nth_weekday_in_month(candidate_year, month, ordinal, weekday)?
                            }
                            YearlyDay::MonthDay(day) => month_day(candidate_year, month, day)?,
                        };
                        Some(day * MINUTES_PER_DAY + time_of_day)
                    })
                    .filter(|&moment| moment >= transition.start)
                    .collect(),
                None => vec![transition.start],
            };
            for moment in candidates {
                if moment <= wall && best.is_none_or(|(when, _)| moment > when) {
                    best = Some((moment, transition.offset_to));
                }
            }
        }
        best.map(|(_, offset)| offset).or_else(|| {
            // Before every transition: use the earliest one's offset.
            self.transitions
                .iter()
                .min_by_key(|transition| transition.start)
                .map(|transition| transition.offset_to)
        })
    }
}

fn parse_utc_offset(text: &str) -> Option<i64> {
    let text = text.trim();
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return None,
    };
    if digits.len() < 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours = digits[0..2].parse::<i64>().ok()?;
    let minutes = digits[2..4].parse::<i64>().ok()?;
    Some(sign * (hours * 60 + minutes))
}

// ---------------------------------------------------------------------------
// Recurrence rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone)]
enum Until {
    Day(i64),
    Moment(When),
}

#[derive(Debug, Clone)]
struct Rule {
    frequency: Frequency,
    interval: i64,
    count: Option<usize>,
    until: Option<Until>,
    /// (ordinal or 0 for every, weekday 0 = Monday)
    by_day: Vec<(i64, i64)>,
    by_month_day: Vec<i64>,
    by_month: Vec<i64>,
    week_start: i64,
}

fn parse_weekday(text: &str) -> Option<i64> {
    Some(match text {
        "MO" => 0,
        "TU" => 1,
        "WE" => 2,
        "TH" => 3,
        "FR" => 4,
        "SA" => 5,
        "SU" => 6,
        _ => return None,
    })
}

fn parse_by_day(text: &str) -> Option<(i64, i64)> {
    let text = text.trim();
    if text.len() < 2 {
        return None;
    }
    let (ordinal, name) = text.split_at(text.len() - 2);
    let weekday = parse_weekday(name)?;
    let ordinal = if ordinal.is_empty() {
        0
    } else {
        let value = ordinal.trim_start_matches('+').parse::<i64>().ok()?;
        if value == 0 || value.abs() > 53 {
            return None;
        }
        value
    };
    Some((ordinal, weekday))
}

fn parse_numbers(text: &str, range: std::ops::RangeInclusive<i64>) -> Option<Vec<i64>> {
    text.split(',')
        .map(|part| {
            let value = part.trim().trim_start_matches('+').parse::<i64>().ok()?;
            (value != 0 && range.contains(&value.abs())).then_some(value)
        })
        .collect()
}

/// `None` when the rule uses something this reader does not handle.
fn parse_rule(text: &str) -> Option<Rule> {
    let mut rule = Rule {
        frequency: Frequency::Daily,
        interval: 1,
        count: None,
        until: None,
        by_day: Vec::new(),
        by_month_day: Vec::new(),
        by_month: Vec::new(),
        week_start: 0,
    };
    let mut frequency = None;
    for part in text.trim().split(';').filter(|part| !part.is_empty()) {
        let (key, value) = part.split_once('=')?;
        let value = value.trim();
        match key.trim().to_ascii_uppercase().as_str() {
            "FREQ" => {
                frequency = Some(match value.to_ascii_uppercase().as_str() {
                    "DAILY" => Frequency::Daily,
                    "WEEKLY" => Frequency::Weekly,
                    "MONTHLY" => Frequency::Monthly,
                    "YEARLY" => Frequency::Yearly,
                    _ => return None,
                })
            }
            "INTERVAL" => {
                rule.interval = value.parse::<i64>().ok().filter(|value| *value >= 1)?;
            }
            "COUNT" => rule.count = Some(value.parse::<usize>().ok().filter(|v| *v >= 1)?),
            "UNTIL" => {
                rule.until = Some(match parse_when_value(value, None, false)? {
                    When::Date(day) => Until::Day(day),
                    moment => Until::Moment(moment),
                })
            }
            "BYDAY" => {
                rule.by_day = value
                    .to_ascii_uppercase()
                    .split(',')
                    .map(parse_by_day)
                    .collect::<Option<_>>()?;
            }
            "BYMONTHDAY" => rule.by_month_day = parse_numbers(value, 1..=31)?,
            "BYMONTH" => {
                rule.by_month = parse_numbers(value, 1..=12)?;
                if rule.by_month.iter().any(|month| *month < 0) {
                    return None;
                }
            }
            "WKST" => rule.week_start = parse_weekday(&value.to_ascii_uppercase())?,
            _ => return None,
        }
    }
    rule.frequency = frequency?;
    let has_ordinal = rule.by_day.iter().any(|(ordinal, _)| *ordinal != 0);
    match rule.frequency {
        Frequency::Daily | Frequency::Weekly if has_ordinal => return None,
        Frequency::Weekly if !rule.by_month_day.is_empty() => return None,
        // An ordinal over the whole year ("20th Monday") is not handled.
        Frequency::Yearly if has_ordinal && rule.by_month.is_empty() => return None,
        _ => {}
    }
    Some(rule)
}

fn month_day(year: i64, month: i64, day: i64) -> Option<i64> {
    let length = days_in_month(year, month);
    let day = if day < 0 { length + day + 1 } else { day };
    (1..=length)
        .contains(&day)
        .then(|| days_from_civil(year, month, day))
}

fn nth_weekday_in_month(year: i64, month: i64, ordinal: i64, target: i64) -> Option<i64> {
    let first = days_from_civil(year, month, 1);
    let length = days_in_month(year, month);
    if ordinal > 0 {
        let offset = (target - weekday(first)).rem_euclid(7) + (ordinal - 1) * 7;
        (offset < length).then_some(first + offset)
    } else {
        let last = first + length - 1;
        let offset = (weekday(last) - target).rem_euclid(7) + (-ordinal - 1) * 7;
        (offset < length).then_some(last - offset)
    }
}

/// Days of one month chosen by BYMONTHDAY/BYDAY, or `default_day`.
fn days_in_month_for_rule(rule: &Rule, year: i64, month: i64, default_day: i64) -> Vec<i64> {
    let by_month_day: Vec<i64> = rule
        .by_month_day
        .iter()
        .filter_map(|&day| month_day(year, month, day))
        .collect();
    let by_day: Vec<i64> = {
        let mut days = Vec::new();
        for &(ordinal, target) in &rule.by_day {
            if ordinal == 0 {
                let first = days_from_civil(year, month, 1);
                let mut day = first + (target - weekday(first)).rem_euclid(7);
                while day < first + days_in_month(year, month) {
                    days.push(day);
                    day += 7;
                }
            } else if let Some(day) = nth_weekday_in_month(year, month, ordinal, target) {
                days.push(day);
            }
        }
        days
    };
    let mut days = match (rule.by_month_day.is_empty(), rule.by_day.is_empty()) {
        (true, true) => month_day(year, month, default_day).into_iter().collect(),
        (false, true) => by_month_day,
        (true, false) => by_day,
        (false, false) => by_month_day
            .into_iter()
            .filter(|day| by_day.contains(day))
            .collect(),
    };
    days.sort_unstable();
    days.dedup();
    days
}

/// Occurrence days of `rule` from `start_day`, until one passes `stop_day`.
/// `accept` decides UNTIL for each candidate; COUNT is applied here.
fn expand_days(
    rule: &Rule,
    start_day: i64,
    stop_day: i64,
    mut within_until: impl FnMut(i64) -> bool,
) -> Vec<i64> {
    let (start_year, start_month, start_dom) = civil_from_days(start_day);
    let start_weekday = weekday(start_day);
    let mut occurrences = Vec::new();
    let mut counted = 0usize;
    let mut emit = |day: i64, occurrences: &mut Vec<i64>| -> bool {
        // Returns false once the series has ended.
        if rule.count.is_some_and(|count| counted >= count) || !within_until(day) {
            return false;
        }
        counted += 1;
        if day <= stop_day {
            occurrences.push(day);
        }
        true
    };
    // DTSTART is always the first occurrence.
    if !emit(start_day, &mut occurrences) {
        return occurrences;
    }

    let month_allowed =
        |day: i64| rule.by_month.is_empty() || rule.by_month.contains(&civil_from_days(day).1);
    for period in 0..MAX_RECURRENCE_PERIODS as i64 {
        let step = period * rule.interval;
        let mut candidates: Vec<i64> = match rule.frequency {
            Frequency::Daily => {
                let day = start_day + step;
                let weekday_ok = rule.by_day.is_empty()
                    || rule
                        .by_day
                        .iter()
                        .any(|(_, target)| *target == weekday(day));
                let month_day_ok = rule.by_month_day.is_empty()
                    || rule.by_month_day.iter().any(|&wanted| {
                        month_day(civil_from_days(day).0, civil_from_days(day).1, wanted)
                            == Some(day)
                    });
                if weekday_ok && month_day_ok {
                    vec![day]
                } else {
                    Vec::new()
                }
            }
            Frequency::Weekly => {
                let week_origin =
                    start_day - (start_weekday - rule.week_start).rem_euclid(7) + step * 7;
                let weekdays: Vec<i64> = if rule.by_day.is_empty() {
                    vec![start_weekday]
                } else {
                    rule.by_day.iter().map(|(_, target)| *target).collect()
                };
                weekdays
                    .into_iter()
                    .map(|target| week_origin + (target - rule.week_start).rem_euclid(7))
                    .collect()
            }
            Frequency::Monthly => {
                let index = start_year * 12 + (start_month - 1) + step;
                let (year, month) = (index.div_euclid(12), index.rem_euclid(12) + 1);
                days_in_month_for_rule(rule, year, month, start_dom)
            }
            Frequency::Yearly => {
                let year = start_year + step;
                let months = if rule.by_month.is_empty() {
                    vec![start_month]
                } else {
                    rule.by_month.clone()
                };
                months
                    .into_iter()
                    .flat_map(|month| days_in_month_for_rule(rule, year, month, start_dom))
                    .collect()
            }
        };
        candidates.retain(|day| *day > start_day && month_allowed(*day));
        candidates.sort_unstable();
        candidates.dedup();
        for day in candidates {
            if day > stop_day || !emit(day, &mut occurrences) {
                return occurrences;
            }
        }
        let period_start = match rule.frequency {
            Frequency::Daily => start_day + step,
            Frequency::Weekly => {
                start_day - (start_weekday - rule.week_start).rem_euclid(7) + step * 7
            }
            Frequency::Monthly => {
                let index = start_year * 12 + (start_month - 1) + step;
                days_from_civil(index.div_euclid(12), index.rem_euclid(12) + 1, 1)
            }
            Frequency::Yearly => days_from_civil(start_year + step, 1, 1),
        };
        if period_start > stop_day {
            break;
        }
    }
    occurrences
}

// ---------------------------------------------------------------------------
// Calendar and events.

#[derive(Debug, Default)]
struct RawEvent {
    uid: String,
    summary: String,
    start: Option<When>,
    end: Option<When>,
    duration: Option<i64>,
    rule: Option<String>,
    exdates: Vec<When>,
    recurrence_id: Option<When>,
    cancelled: bool,
}

#[derive(Debug, Default)]
struct Calendar {
    events: Vec<RawEvent>,
    zones: HashMap<String, TimeZoneRules>,
}

fn parse_calendar(input: &str) -> AppResult<Calendar> {
    let lines = unfold(input.trim_start_matches('\u{feff}'));
    if !lines
        .first()
        .is_some_and(|line| line.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err("calendar feed is not an iCalendar (BEGIN:VCALENDAR missing)".into());
    }
    let mut calendar = Calendar::default();
    let mut stack: Vec<String> = Vec::new();
    let mut event: Option<RawEvent> = None;
    let mut zone_id: Option<String> = None;
    let mut zone = TimeZoneRules::default();
    let mut transition: Option<(Option<i64>, Option<i64>, Option<String>)> = None;

    for line in &lines {
        let Some(property) = parse_property(line) else {
            continue;
        };
        match property.name.as_str() {
            "BEGIN" => {
                let component = property.value.trim().to_ascii_uppercase();
                match component.as_str() {
                    "VEVENT" if stack.last().is_some_and(|top| top == "VCALENDAR") => {
                        event = Some(RawEvent::default())
                    }
                    "VTIMEZONE" => {
                        zone_id = None;
                        zone = TimeZoneRules::default();
                    }
                    "STANDARD" | "DAYLIGHT"
                        if stack.last().is_some_and(|top| top == "VTIMEZONE") =>
                    {
                        transition = Some((None, None, None))
                    }
                    _ => {}
                }
                stack.push(component);
                continue;
            }
            "END" => {
                let component = property.value.trim().to_ascii_uppercase();
                if stack.last() == Some(&component) {
                    stack.pop();
                }
                match component.as_str() {
                    "VEVENT" => {
                        if let Some(finished) = event.take() {
                            calendar.events.push(finished);
                        }
                    }
                    "STANDARD" | "DAYLIGHT" => {
                        if let Some((Some(start), Some(offset_to), rule)) = transition.take() {
                            zone.transitions.push(Transition {
                                start,
                                offset_to,
                                yearly: rule.as_deref().and_then(parse_yearly_transition),
                            });
                        }
                    }
                    "VTIMEZONE" => {
                        if let Some(id) = zone_id.take() {
                            calendar.zones.insert(id, std::mem::take(&mut zone));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            _ => {}
        }

        match stack.last().map(String::as_str) {
            Some("VEVENT") => {
                let Some(event) = event.as_mut() else {
                    continue;
                };
                match property.name.as_str() {
                    "UID" => event.uid = property.value.trim().to_owned(),
                    "SUMMARY" => event.summary = unescape_text(&property.value),
                    "DTSTART" => event.start = parse_when(&property),
                    "DTEND" => event.end = parse_when(&property),
                    "DURATION" => event.duration = parse_duration_minutes(&property.value),
                    "RRULE" => event.rule = Some(property.value.clone()),
                    "EXDATE" => {
                        let date_only = property
                            .param("VALUE")
                            .is_some_and(|value| value.eq_ignore_ascii_case("DATE"));
                        event
                            .exdates
                            .extend(property.value.split(',').filter_map(|value| {
                                parse_when_value(value, property.param("TZID"), date_only)
                            }));
                    }
                    "RECURRENCE-ID" => event.recurrence_id = parse_when(&property),
                    "STATUS" => {
                        event.cancelled = property.value.trim().eq_ignore_ascii_case("CANCELLED")
                    }
                    _ => {}
                }
            }
            Some("VTIMEZONE") => {
                if property.name == "TZID" {
                    zone_id = Some(property.value.trim().to_owned());
                }
            }
            Some("STANDARD" | "DAYLIGHT") => {
                if let Some(transition) = transition.as_mut() {
                    match property.name.as_str() {
                        "DTSTART" => {
                            transition.0 = match parse_when_value(&property.value, None, false) {
                                Some(When::Time(minutes, _)) => Some(minutes),
                                Some(When::Date(day)) => Some(day * MINUTES_PER_DAY),
                                None => None,
                            }
                        }
                        "TZOFFSETTO" => transition.1 = parse_utc_offset(&property.value),
                        "RRULE" => transition.2 = Some(property.value.clone()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(calendar)
}

fn parse_yearly_transition(text: &str) -> Option<(i64, YearlyDay)> {
    let rule = parse_rule(text)?;
    if rule.frequency != Frequency::Yearly || rule.by_month.len() != 1 {
        return None;
    }
    let month = rule.by_month[0];
    match (rule.by_day.as_slice(), rule.by_month_day.as_slice()) {
        ([(ordinal, weekday)], []) if *ordinal != 0 => Some((
            month,
            YearlyDay::Weekday {
                ordinal: *ordinal,
                weekday: *weekday,
            },
        )),
        ([], [day]) => Some((month, YearlyDay::MonthDay(*day))),
        _ => None,
    }
}

/// One concrete occurrence in local time.
#[derive(Debug)]
struct Instance {
    summary: String,
    kind: InstanceKind,
}

#[derive(Debug)]
enum InstanceKind {
    /// Local days, end exclusive.
    AllDay { start: i64, end: i64 },
    /// Local minutes, end exclusive.
    Timed { start: i64, end: i64 },
}

impl Calendar {
    fn offset(&self, zone: &Zone, wall: i64, context: &TimeContext) -> i64 {
        match zone {
            Zone::Utc => 0,
            Zone::Floating => context.local_offset_minutes,
            Zone::Named(name) if name == &context.local_timezone => context.local_offset_minutes,
            Zone::Named(name) => self
                .zones
                .get(name)
                .and_then(|rules| rules.offset_at(wall))
                .unwrap_or(context.local_offset_minutes),
        }
    }

    fn to_utc(&self, wall: i64, zone: &Zone, context: &TimeContext) -> i64 {
        wall - self.offset(zone, wall, context)
    }

    /// A key that matches an occurrence with its EXDATE or RECURRENCE-ID.
    fn occurrence_key(&self, when: &When, context: &TimeContext) -> String {
        match when {
            When::Date(day) => format!("D{day}"),
            When::Time(wall, zone) => format!("T{}", self.to_utc(*wall, zone, context)),
        }
    }

    fn instances(
        &self,
        first_day: i64,
        last_day: i64,
        context: &TimeContext,
        report: &mut IcalReport,
    ) -> Vec<Instance> {
        let overridden: HashSet<(String, String)> = self
            .events
            .iter()
            .filter_map(|event| {
                let id = event.recurrence_id.as_ref()?;
                Some((event.uid.clone(), self.occurrence_key(id, context)))
            })
            .collect();

        let mut instances = Vec::new();
        for event in &self.events {
            let Some(start) = event.start.clone() else {
                continue;
            };
            if event.cancelled {
                continue;
            }
            let summary = if event.summary.is_empty() {
                "(無題)".to_owned()
            } else {
                event.summary.clone()
            };

            // Length of one occurrence: days for all-day, minutes for timed.
            let length = match (&start, &event.end) {
                (When::Date(start), Some(When::Date(end))) => (end - start).max(1),
                (When::Date(_), _) => event
                    .duration
                    .map(|minutes| (minutes / MINUTES_PER_DAY).max(1))
                    .unwrap_or(1),
                (When::Time(wall, zone), Some(When::Time(end_wall, end_zone))) => {
                    (self.to_utc(*end_wall, end_zone, context) - self.to_utc(*wall, zone, context))
                        .max(0)
                }
                (When::Time(..), _) => event.duration.unwrap_or(0).max(0),
            };

            let start_days: Vec<i64> = match (&event.rule, &event.recurrence_id) {
                (Some(rule_text), None) => {
                    let Some(rule) = parse_rule(rule_text) else {
                        report.skipped_unsupported += 1;
                        continue;
                    };
                    let (start_day, time_of_day) = match &start {
                        When::Date(day) => (*day, None),
                        When::Time(wall, _) => (
                            wall.div_euclid(MINUTES_PER_DAY),
                            Some(wall.rem_euclid(MINUTES_PER_DAY)),
                        ),
                    };
                    let until = rule.until.clone();
                    let within_until = |day: i64| match &until {
                        None => true,
                        Some(Until::Day(until_day)) => day <= *until_day,
                        Some(Until::Moment(When::Time(until_wall, until_zone))) => {
                            match (&start, time_of_day) {
                                (When::Time(_, zone), Some(time)) => {
                                    self.to_utc(day * MINUTES_PER_DAY + time, zone, context)
                                        <= self.to_utc(*until_wall, until_zone, context)
                                }
                                _ => day <= until_wall.div_euclid(MINUTES_PER_DAY),
                            }
                        }
                        Some(Until::Moment(When::Date(until_day))) => day <= *until_day,
                    };
                    // Two spare days cover a time-zone shift across midnight.
                    expand_days(&rule, start_day, last_day + 2, within_until)
                }
                _ => vec![match &start {
                    When::Date(day) => *day,
                    When::Time(wall, _) => wall.div_euclid(MINUTES_PER_DAY),
                }],
            };

            let excluded: HashSet<String> = event
                .exdates
                .iter()
                .map(|when| self.occurrence_key(when, context))
                .collect();
            for day in start_days {
                let occurrence = match &start {
                    When::Date(_) => When::Date(day),
                    When::Time(wall, zone) => When::Time(
                        day * MINUTES_PER_DAY + wall.rem_euclid(MINUTES_PER_DAY),
                        zone.clone(),
                    ),
                };
                let key = self.occurrence_key(&occurrence, context);
                if excluded.contains(&key) {
                    continue;
                }
                if event.recurrence_id.is_none()
                    && event.rule.is_some()
                    && overridden.contains(&(event.uid.clone(), key))
                {
                    continue;
                }
                let kind = match occurrence {
                    When::Date(day) => InstanceKind::AllDay {
                        start: day,
                        end: day + length,
                    },
                    When::Time(wall, zone) => {
                        let local =
                            self.to_utc(wall, &zone, context) + context.local_offset_minutes;
                        InstanceKind::Timed {
                            start: local,
                            end: local + length,
                        }
                    }
                };
                let (first, last) = kind.local_days();
                if last >= first_day && first <= last_day {
                    instances.push(Instance {
                        summary: summary.clone(),
                        kind,
                    });
                }
            }
        }
        instances
    }
}

impl InstanceKind {
    /// First and last local day the occurrence touches.
    fn local_days(&self) -> (i64, i64) {
        match *self {
            InstanceKind::AllDay { start, end } => (start, (end - 1).max(start)),
            InstanceKind::Timed { start, end } => {
                let first = start.div_euclid(MINUTES_PER_DAY);
                let last = if end > start {
                    (end - 1).div_euclid(MINUTES_PER_DAY)
                } else {
                    first
                };
                (first, last)
            }
        }
    }
}

impl Instance {
    fn place(
        &self,
        first_day: i64,
        last_day: i64,
        entries: &mut HashMap<i64, Vec<(i64, String)>>,
        report: &mut IcalReport,
    ) {
        let (first, last) = self.kind.local_days();
        let mut placed = false;
        for day in first.max(first_day)..=last.min(last_day) {
            let (order, text) = match self.kind {
                InstanceKind::Timed { start, .. } if day == first => {
                    let minute_of_day = start.rem_euclid(MINUTES_PER_DAY);
                    (
                        minute_of_day,
                        format!(
                            "{:02}:{:02} {}",
                            minute_of_day / 60,
                            minute_of_day % 60,
                            self.summary
                        ),
                    )
                }
                _ => (-1, self.summary.clone()),
            };
            entries
                .entry(day)
                .or_default()
                .push((order, truncate_chars(&text, MAX_EVENT_CHARS)));
            placed = true;
        }
        if placed {
            report.shown += 1;
        }
    }
}

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> TimeContext {
        TimeContext {
            local_offset_minutes: 540,
            local_timezone: "Asia/Tokyo".to_owned(),
        }
    }

    fn date(year: u16, month: u8, day: u8) -> CalendarDate {
        CalendarDate { year, month, day }
    }

    fn feed(events: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\n{events}END:VCALENDAR\r\n")
    }

    fn run(
        events: &str,
        first: CalendarDate,
        last: CalendarDate,
    ) -> HashMap<CalendarDate, Vec<String>> {
        events_by_day(&[feed(events)], first, last, &context())
            .unwrap()
            .0
    }

    #[test]
    fn day_numbers_round_trip() {
        for days in [-1000, 0, 59, 365, 20_000, 2_932_896] {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(weekday(day_number(date(2026, 12, 19))), 5); // Saturday
    }

    #[test]
    fn timed_utc_and_local_events_are_placed_in_local_time() {
        let events = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261220T003000Z\r\nDTEND:20261220T013000Z\r\nSUMMARY:朝会\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nDTSTART;TZID=Asia/Tokyo:20261220T140000\r\nDTEND;TZID=Asia/Tokyo:20261220T150000\r\nSUMMARY:打ち合わせ\\, 会議室A\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:c\r\nDTSTART;VALUE=DATE:20261220\r\nDTEND;VALUE=DATE:20261222\r\nSUMMARY:旅行\r\nEND:VEVENT\r\n";
        let days = run(events, date(2026, 12, 13), date(2027, 1, 2));
        assert_eq!(
            days[&date(2026, 12, 20)],
            vec!["旅行", "09:30 朝会", "14:00 打ち合わせ, 会議室A"]
        );
        assert_eq!(days[&date(2026, 12, 21)], vec!["旅行"]);
        assert!(!days.contains_key(&date(2026, 12, 22)));
    }

    #[test]
    fn folded_lines_and_cancelled_events() {
        let events = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=Asia/Tokyo:20261221T100000\r\nSUMMARY:とても長い\r\n 件名\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nSTATUS:CANCELLED\r\nDTSTART;TZID=Asia/Tokyo:20261221T110000\r\nSUMMARY:中止\r\nEND:VEVENT\r\n";
        let days = run(events, date(2026, 12, 13), date(2027, 1, 2));
        assert_eq!(days[&date(2026, 12, 21)], vec!["10:00 とても長い件名"]);
    }

    #[test]
    fn weekly_rule_with_exdate_and_moved_occurrence() {
        let events = "BEGIN:VEVENT\r\nUID:w\r\nDTSTART;TZID=Asia/Tokyo:20261201T093000\r\nDTEND;TZID=Asia/Tokyo:20261201T100000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=TU,TH\r\nEXDATE;TZID=Asia/Tokyo:20261215T093000\r\nSUMMARY:定例\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:w\r\nRECURRENCE-ID;TZID=Asia/Tokyo:20261217T093000\r\nDTSTART;TZID=Asia/Tokyo:20261218T160000\r\n\
DTEND;TZID=Asia/Tokyo:20261218T163000\r\nSUMMARY:定例(振替)\r\nEND:VEVENT\r\n";
        let days = run(events, date(2026, 12, 13), date(2026, 12, 26));
        assert!(!days.contains_key(&date(2026, 12, 15)));
        assert!(!days.contains_key(&date(2026, 12, 17)));
        assert_eq!(days[&date(2026, 12, 18)], vec!["16:00 定例(振替)"]);
        assert_eq!(days[&date(2026, 12, 22)], vec!["09:30 定例"]);
        assert_eq!(days[&date(2026, 12, 24)], vec!["09:30 定例"]);
    }

    #[test]
    fn count_until_and_interval_end_a_series() {
        let events = "BEGIN:VEVENT\r\nUID:c\r\nDTSTART;VALUE=DATE:20261214\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:3日間\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:u\r\nDTSTART:20261213T230000Z\r\nRRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20261227T220000Z\r\nSUMMARY:隔週\r\nEND:VEVENT\r\n";
        let days = run(events, date(2026, 12, 13), date(2027, 1, 2));
        let with = |text: &str| {
            let mut found: Vec<CalendarDate> = days
                .iter()
                .filter(|(_, lines)| lines.iter().any(|line| line.ends_with(text)))
                .map(|(day, _)| *day)
                .collect();
            found.sort();
            found
        };
        assert_eq!(
            with("3日間"),
            vec![date(2026, 12, 14), date(2026, 12, 15), date(2026, 12, 16)]
        );
        // 23:00 UTC on Sunday is 08:00 Monday in Japan; 12/27 23:00Z is past UNTIL.
        assert_eq!(with("隔週"), vec![date(2026, 12, 14)]);
        assert_eq!(days[&date(2026, 12, 14)][1], "08:00 隔週");
    }

    #[test]
    fn monthly_and_yearly_rules() {
        let events = "BEGIN:VEVENT\r\nUID:m\r\nDTSTART;VALUE=DATE:20260130\r\nRRULE:FREQ=MONTHLY;BYDAY=-1WE\r\nSUMMARY:月末水曜\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:d\r\nDTSTART;VALUE=DATE:20250131\r\nRRULE:FREQ=MONTHLY\r\nSUMMARY:31日\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:y\r\nDTSTART;VALUE=DATE:20001225\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:クリスマス\r\nEND:VEVENT\r\n";
        let days = run(events, date(2026, 12, 1), date(2026, 12, 31));
        assert_eq!(days[&date(2026, 12, 30)], vec!["月末水曜"]);
        assert_eq!(days[&date(2026, 12, 31)], vec!["31日"]);
        assert_eq!(days[&date(2026, 12, 25)], vec!["クリスマス"]);
        assert_eq!(days.len(), 3);
    }

    #[test]
    fn unsupported_rules_are_left_out_and_counted() {
        let events = "BEGIN:VEVENT\r\nUID:s\r\nDTSTART;VALUE=DATE:20261201\r\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\r\nSUMMARY:最終平日\r\nEND:VEVENT\r\n";
        let (days, report) = events_by_day(
            &[feed(events)],
            date(2026, 12, 1),
            date(2026, 12, 31),
            &context(),
        )
        .unwrap();
        assert!(days.is_empty());
        assert_eq!(report.skipped_unsupported, 1);
    }

    #[test]
    fn other_time_zones_use_their_vtimezone_with_daylight_saving() {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n\
BEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nDTSTART:20070311T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\n\
BEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nDTSTART:20071104T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
        let events = format!(
            "{zone}BEGIN:VEVENT\r\nUID:n\r\nDTSTART;TZID=America/New_York:20261218T190000\r\nSUMMARY:冬\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:s\r\nDTSTART;TZID=America/New_York:20260715T190000\r\nSUMMARY:夏\r\nEND:VEVENT\r\n"
        );
        let winter = run(&events, date(2026, 12, 13), date(2027, 1, 2));
        assert_eq!(winter[&date(2026, 12, 19)], vec!["09:00 冬"]);
        let summer = run(&events, date(2026, 7, 1), date(2026, 7, 31));
        assert_eq!(summer[&date(2026, 7, 16)], vec!["08:00 夏"]);
    }

    #[test]
    fn a_day_keeps_up_to_the_data_limit_and_rejects_non_calendars() {
        let events: String = (0..MAX_EVENTS_PER_DAY + 2)
            .map(|index| {
                format!(
                    "BEGIN:VEVENT\r\nUID:{index}\r\nDTSTART;TZID=Asia/Tokyo:20261222T10{index:02}00\r\nSUMMARY:予定{index}\r\nEND:VEVENT\r\n"
                )
            })
            .collect();
        let days = run(&events, date(2026, 12, 13), date(2027, 1, 2));
        assert_eq!(days[&date(2026, 12, 22)].len(), MAX_EVENTS_PER_DAY);
        assert_eq!(days[&date(2026, 12, 22)][0], "10:00 予定0");
        assert!(events_by_day(
            &["<html></html>".to_owned()],
            date(2026, 12, 13),
            date(2027, 1, 2),
            &context()
        )
        .is_err());
    }
}
