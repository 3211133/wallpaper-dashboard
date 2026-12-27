//! The short forms of the components (`<clock style=... time-size=...>`,
//! `<week offset=...>` and so on, without child elements) written out as
//! the elements they stand for. The renderer only knows the written-out
//! form; compile-layout writes it to the compiled layout.

use super::source::escape_attribute;
use super::{
    format_percent, BatteryLayout, ClockLayout, ClockStyle, NewsLayout, SkyLayout, SystemLayout,
    WeekLayout,
};

/// A size in basis points, kept within what the building blocks accept.
fn size(basis_points: u32) -> String {
    format_percent(basis_points.clamp(10, 2_000))
}

fn length(basis_points: u32) -> String {
    format_percent(basis_points.min(2_000))
}

/// An attribute value of the short form, as an attribute value.
fn text(value: &str) -> String {
    escape_attribute(value)
}

/// Words of the short form shown as they are: braces doubled, so the
/// written-out element does not read them as {placeholders}.
fn words(value: &str) -> String {
    escape_attribute(&value.replace('{', "{{").replace('}', "}}"))
}

/// An item width, which may reach the whole width.
fn item_width(basis_points: u32) -> String {
    format_percent(basis_points.clamp(1, 10_000))
}

pub(super) fn clock(clock: &ClockLayout) -> String {
    let date = text(&clock.date_format);
    let time = text(&clock.time_format);
    match clock.style {
        // The old drawing counted the space after the last character, so
        // the digits end one dot short of the edge.
        ClockStyle::Pixel => format!(
            r#"<clock><box padding="inner"><column gap="{gap}">
  <row justify="end"><digits value="{date}" size="{date_size}" color="muted" /><spacer size="{date_dot}" /></row>
  <row justify="end"><digits value="{time}" size="{time_size}" color="text" /><spacer size="{time_dot}" /></row>
</column></box></clock>"#,
            gap = length(clock.date_size * 2 / 7),
            date_size = size(clock.date_size),
            time_size = size(clock.time_size),
            date_dot = length(clock.date_size / 7),
            time_dot = length(clock.time_size / 7),
        ),
        // The time's em box starts above its digits: it is pulled up to
        // overlap the date's, as the old drawing placed it.
        ClockStyle::Thin => {
            let date_size = clock.date_size * 4 / 3;
            let time_size = clock.time_size * 7 / 5;
            format!(
                r#"<clock><box padding="inner">
  <text value="{date}" size="{date_px}" color="muted" align="end" font="Yu Gothic UI" font-weight="300" />
  <spacer size="-{back}" />
  <text value="{time}" size="{time_px}" color="text" align="end" font="Segoe UI Light" font-weight="300" />
</box></clock>"#,
                date_px = size(date_size),
                time_px = size(time_size),
                back = length(date_size / 4 + time_size / 6),
            )
        }
    }
}

pub(super) fn system(system: &SystemLayout) -> String {
    let font = system.font_size;
    let items: Vec<&str> = system.items.iter().map(|item| item.key()).collect();
    let drives = system
        .drives
        .as_ref()
        .map(|drives| {
            let letters: Vec<String> = drives.iter().map(char::to_string).collect();
            format!(r#" drives="{}""#, letters.join(" "))
        })
        .unwrap_or_default();
    // A value in a box 2.4 times the font high (digits at its foot), the
    // gauge, and the label, centered as one block.
    format!(
        r#"<system items="{items}"{drives} warning-at="{warning}" critical-at="{critical}" cpu-label="{cpu}" memory-label="{memory}" disk-label="{disk}" uptime-label="{uptime}" item-width="{width}" gap="inner*3">
  <column justify="center">
    <spacer size="{above}" />
    <digits value="{{value}}" size="{digits}" align="center" fit="none" />
    <spacer size="inner/2" />
    <bar size="{bar}" if="gauge" />
    <spacer size="{bar}" if="not-gauge" />
    <spacer size="{label_gap}" />
    <text value="{{label}}" size="{label}" color="muted" align="center" />
    <spacer size="{below}" />
  </column>
</system>"#,
        items = items.join(" "),
        warning = system.warning_at,
        critical = system.critical_at,
        cpu = text(&system.cpu_label),
        memory = text(&system.memory_label),
        disk = text(&system.disk_label),
        uptime = text(&system.uptime_label),
        width = item_width(font * 111 / 20),
        above = length(font * 24 / 25),
        digits = size(font * 36 / 25),
        bar = size(font / 5),
        label_gap = length(46u32.saturating_sub(font / 8)),
        label = size(font * 4 / 5),
        below = length(font / 5 + font / 8),
    )
}

pub(super) fn battery(battery: &BatteryLayout) -> String {
    let font = battery.font_size;
    let digits = font * 2 / 3;
    format!(
        r#"<battery warning-at="{warning}" critical-at="{critical}" item-width="{width}" gap="inner*2">
  <column justify="center" align="center">
    <icon kind="device" value="{{device}}" size="{icon}" />
    <spacer size="inner/2" />
    <bar size="{bar}" length="{icon}" />
    <spacer size="inner/2" />
    <spacer size="{around}" />
    <digits value="{{value}}" size="{digits}" color="level" align="center" if="warning" />
    <digits value="{{value}}" size="{digits}" color="text" align="center" if="not-warning" />
    <spacer size="{around}" />
  </column>
</battery>"#,
        warning = battery.warning_at,
        critical = battery.critical_at,
        width = item_width(font * 3),
        icon = size(font * 12 / 5),
        bar = size(font / 5),
        digits = size(digits),
        around = length((font - digits) / 2),
    )
}

pub(super) fn week(week: &WeekLayout) -> String {
    let day = week.date_size * 36 / 25;
    let detail = week.detail_size;
    let stroke = if week.offset == 0 {
        "panel"
    } else {
        "panel 67%"
    };
    let weather = if week.show_weather {
        format!(
            r#"
    <row justify="end" align="center" gap="{gap}" if="weather">
      <digits value="{{temps}}" size="{temps}" color="accent" align="end" />
      <icon value="{{weather}}" size="{icon}" />
    </row>"#,
            gap = length(week.weather_size / 2),
            temps = size(week.weather_size * 13 / 10),
            icon = size(week.weather_size * 2),
        )
    } else {
        String::new()
    };
    let mut attributes = format!(r#"week="{}""#, week.offset);
    if week.day_offset != 0 || week.day_count != 7 {
        attributes.push_str(&format!(
            r#" day-offset="{}" day-count="{}""#,
            week.day_offset, week.day_count
        ));
    }
    format!(
        r#"<days {attributes}>
  <box stroke="{stroke}" fill="background" padding="inner" gap="0.37%">
    <when test="today" stroke="accent" fill="accent 12%" />
    <when test="past" fade="45" />
    <row align="end">
      <digits value="{{month}}/" size="{month}" color="day-color" if="first-column month-start" />
      <digits value="{{day}}" size="{day_size}" color="day-color" />
    </row>
    <spacer size="0.40%" />
    <text value="{{holiday}}" size="{detail_size}" color="holiday" if="holiday" />
    <events max="{max}" size="{detail_size}" more="{more}" weight="1" />{weather}
  </box>
</days>"#,
        month = size(week.date_size * 4 / 5),
        day_size = size(day),
        detail_size = size(detail),
        max = week.max_events,
        more = text(&week.more_text),
    )
}

pub(super) fn news(news: &NewsLayout) -> String {
    let font = news.font_size;
    let stale_heading = if news.stale_text.is_empty() {
        news.title.clone()
    } else {
        format!("{}　・{}", news.title, news.stale_text)
    };
    format!(
        r#"<news>
  <box stroke="panel" fill="background" padding="inner" gap="inner">
    <text value="{title}" size="{size}" color="accent" if="not-stale" />
    <text value="{stale}" size="{size}" color="warning" if="stale" />
    <column weight="1" gap="inner/2">
      <headlines max="{max}" columns="{columns}" size="{size}" line-gap="inner/2" column-gap="inner*3" divider="panel" empty="{empty}" weight="1" />
      <text value="{{attribution}}" size="{small}" color="muted" if="attribution" />
    </column>
  </box>
</news>"#,
        title = words(&news.title),
        stale = words(&stale_heading),
        size = size(font),
        max = news.max_items,
        columns = news.columns,
        empty = text(&news.empty_text),
        small = size((font * 2 / 3).max(74)),
    )
}

pub(super) fn sky(sky: &SkyLayout) -> String {
    let font = sky.font_size;
    let value = font * 14 / 9;
    let row = |label: &str, value_xml: String| {
        format!(
            r#"
      <row weight="1" align="center">
        <text value="{label}" size="{font}" color="muted" />
        {value_xml}
      </row>"#,
            label = words(label),
            font = size(font),
        )
    };
    let digits = |name: &str, extra: &str| {
        format!(
            r#"<digits value="{{{name}}}" size="{value}"{extra} />"#,
            value = size(value)
        )
    };
    let rain = format!(
        "{}\n        {}",
        digits("rain", r#" color="saturday" if="rain-high""#),
        digits("rain", r#" if="not-rain-high""#)
    );
    let names: Vec<String> = sky.moon_names.iter().map(|name| text(name)).collect();
    format!(
        r#"<sky rain-highlight-at="{highlight}" moon-names="{names}">
  <box stroke="panel" fill="background" padding="inner" gap="inner">
    <text value="{title}" size="{font_size}" color="accent" />
    <column weight="1">{rain_row}
      <line />{sunrise_row}
      <line />{sunset_row}
      <line />
      <row weight="1" align="center" gap="{moon_gap}">
        <text value="{{moon-name}}" size="{font_size}" color="muted" />
        <moon size="{moon}" />
        {moon_age}
      </row>
    </column>
  </box>
</sky>"#,
        highlight = sky.rain_highlight_at,
        names = names.join(","),
        title = words(&sky.title),
        font_size = size(font),
        rain_row = row(&sky.rain_label, rain),
        sunrise_row = row(&sky.sunrise_label, digits("sunrise", "")),
        sunset_row = row(&sky.sunset_label, digits("sunset", "")),
        moon_gap = length(value * 3 / 7),
        moon = size(value * 9 / 7),
        moon_age = digits("moon-age", ""),
    )
}
