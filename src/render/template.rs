//! Draws the components: the data each one supplies, and the elements
//! written for it in the layout (layout::template).

use super::canvas::{frame_width, mix, percentage_pixels, Canvas, TextAlign, TextStyle};
use super::{device_icon, moon, weather_icon, Pass};
use crate::calendar::{CalendarDate, Holidays};
use crate::clock::LocalDateTime;
use crate::data::{CalendarSnapshot, DaySky};
use crate::devices::DeviceKind;
use crate::layout::template::{
    Align, BoxElement, Color, ColorBase, Component, Condition, Element, ElementKind, IconKind,
    Length, Repeat, Scope, SkySettings, SystemSettings, Test,
};
use crate::layout::{fill_template, Direction, Layout, PixelRegion, SystemItem};
use crate::platform::bluetooth_battery::BluetoothBattery;
use crate::platform::system_stats::SystemStats;
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

/// Everything the components draw from.
pub(super) struct Sources<'a> {
    pub dates: &'a [CalendarDate],
    pub today: CalendarDate,
    pub clock: LocalDateTime,
    pub calendar: Option<&'a CalendarSnapshot>,
    pub holidays: &'a Holidays,
    pub batteries: &'a [BluetoothBattery],
    pub stats: &'a SystemStats,
}

/// What one drawing of a component's element knows: inserted values,
/// conditions that hold, and the lists and numbers some blocks draw.
#[derive(Default)]
struct Data<'a> {
    values: Vec<(&'static str, String)>,
    holds: Vec<Test>,
    day_color: Option<[u8; 3]>,
    level: Option<[u8; 3]>,
    events: &'a [String],
    headlines: &'a [String],
    percent: Option<u8>,
    device: Option<DeviceKind>,
    moon_age: Option<f64>,
}

impl Data<'_> {
    fn holds(&self, condition: Condition) -> bool {
        self.holds.contains(&condition.test) != condition.negated
    }

    fn shows(&self, element: &Element) -> bool {
        element.show_if.is_empty()
            || element
                .show_if
                .iter()
                .any(|&condition| self.holds(condition))
    }

    fn fill(&self, template: &str) -> AppResult<String> {
        let values: Vec<(&str, &str)> = self
            .values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        Ok(fill_template(template, &values)?)
    }
}

/// Colors, sizes and the data of the drawing in progress.
#[derive(Clone, Copy)]
struct Env<'a> {
    layout: &'a Layout,
    canvas_height: i32,
    inner_padding: i32,
    data: &'a Data<'a>,
    /// Everything drawn fades this many percent toward this color.
    fade: Option<([u8; 3], u8)>,
}

impl Env<'_> {
    fn pixels(&self, size: u32) -> i32 {
        percentage_pixels(size, self.canvas_height)
    }

    fn length(&self, length: Length) -> i32 {
        match length {
            Length::Percent(0) => 0,
            Length::Percent(value) => self.pixels(value),
            Length::HalfInner(halves) => self.inner_padding * i32::from(halves) / 2,
            Length::Back(value) => -self.pixels(value),
        }
    }

    fn color(&self, color: Color) -> [u8; 3] {
        let layout = self.layout;
        let base = match color.base {
            ColorBase::Background => layout.background,
            ColorBase::Panel => layout.panel,
            ColorBase::Accent => layout.accent,
            ColorBase::Text => layout.text,
            ColorBase::Muted => layout.muted,
            ColorBase::Saturday => layout.saturday,
            ColorBase::Holiday => layout.holiday,
            ColorBase::Warning => layout.warning,
            ColorBase::Critical => layout.critical,
            ColorBase::DayColor => self.data.day_color.unwrap_or(layout.text),
            ColorBase::Level => self.data.level.unwrap_or(layout.accent),
            ColorBase::Rgb(rgb) => rgb,
        };
        let mixed = match color.percent {
            Some(percent) => mix(layout.background, base, u16::from(percent), 100),
            None => base,
        };
        self.faded(mixed)
    }

    fn faded(&self, color: [u8; 3]) -> [u8; 3] {
        match self.fade {
            Some((toward, percent)) => mix(color, toward, u16::from(percent), 100),
            None => color,
        }
    }

    /// Scale of bitmap characters `size` high.
    fn digit_scale(&self, size: u32) -> i32 {
        (self.pixels(size) / 7).max(1)
    }
}

/// An Env without data yet.
#[derive(Clone, Copy)]
struct Base<'l> {
    layout: &'l Layout,
    canvas_height: i32,
    inner_padding: i32,
}

impl<'l> Base<'l> {
    fn with<'a>(self, data: &'a Data<'a>) -> Env<'a>
    where
        'l: 'a,
    {
        Env {
            layout: self.layout,
            canvas_height: self.canvas_height,
            inner_padding: self.inner_padding,
            data,
            fade: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_component(
    canvas: &mut Canvas,
    region: PixelRegion,
    inner_padding: i32,
    layout: &Layout,
    component: &Component,
    sources: &Sources,
    canvas_height: i32,
    pass: Pass,
) -> AppResult<()> {
    let base = Base {
        layout,
        canvas_height,
        inner_padding,
    };
    let none = Data::default();
    let body = &component.body;
    match &component.scope {
        Scope::Days(days) => {
            let count = i32::from(days.day_count);
            if region.width < count {
                return Err("<days> region is too narrow for its day count".into());
            }
            let gap = match days.gap {
                Some(gap) => base.with(&none).length(gap),
                None if count == 1 => 0,
                None => (region.width / 240)
                    .clamp(4, 12)
                    .min((region.width - count) / (count - 1)),
            };
            let weights: Vec<u32> = if days.weights.is_empty() {
                vec![1; usize::from(days.day_count)]
            } else {
                days.weights.clone()
            };
            let component_order = canvas.order.0;
            let mut x = region.x;
            for (column, width) in share(region.width - gap * (count - 1), &weights)
                .into_iter()
                .enumerate()
            {
                canvas.set_order((component_order, column + 1));
                let cell = PixelRegion { x, width, ..region };
                x += width + gap;
                let date = sources.dates
                    [usize::from(days.week) * 7 + usize::from(days.day_offset) + column];
                let data = day_data(date, column, layout, sources);
                draw_body(canvas, body, cell, base.with(&data), pass)?;
            }
        }
        Scope::Clock => {
            let data = clock_data(sources.clock);
            draw_body(canvas, body, region, base.with(&data), pass)?;
        }
        Scope::Sky(sky) => {
            let data = sky_data(sky, sources);
            draw_body(canvas, body, region, base.with(&data), pass)?;
        }
        Scope::News => {
            let data = news_data(sources.calendar);
            draw_body(canvas, body, region, base.with(&data), pass)?;
        }
        // How many drives or devices there are changes, so nothing of
        // these goes to the static layer.
        Scope::System(system) => {
            if !pass.draws_dynamic() {
                return Ok(());
            }
            let items = system_data(system, layout, sources.stats)?;
            let gap = base.with(&none).length(system.repeat.gap);
            let component_order = canvas.order.0;
            let mut x = region.x;
            for (index, data) in items.iter().enumerate() {
                let width = item_width(body, system.repeat, base.with(data), region);
                if x + width > region.x + region.width {
                    break;
                }
                canvas.set_order((component_order, index + 1));
                draw(
                    canvas,
                    body,
                    PixelRegion { x, width, ..region },
                    base.with(data),
                )?;
                x += width + gap;
            }
        }
        Scope::Battery(battery) => {
            if !pass.draws_dynamic() {
                return Ok(());
            }
            let Some(first) = sources.batteries.first() else {
                return Ok(());
            };
            let gap = base.with(&none).length(battery.repeat.gap);
            let first = battery_data(first, battery.warning_at, battery.critical_at, layout);
            let width = item_width(body, battery.repeat, base.with(&first), region);
            let slots = visible_count(sources.batteries.len(), region.width, width, gap);
            let component_order = canvas.order.0;
            // Right-aligned, in the order given.
            for (position, device) in devices_to_show(sources.batteries, slots)
                .into_iter()
                .rev()
                .enumerate()
            {
                canvas.set_order((component_order, position + 1));
                let x =
                    region.x + region.width - (position as i32 + 1) * width - position as i32 * gap;
                let data = battery_data(device, battery.warning_at, battery.critical_at, layout);
                draw(
                    canvas,
                    body,
                    PixelRegion { x, width, ..region },
                    base.with(&data),
                )?;
            }
        }
    }
    Ok(())
}

fn item_width(body: &Element, repeat: Repeat, env: Env, region: PixelRegion) -> i32 {
    match repeat.item_width {
        Some(width) => env.length(width),
        None => measure(body, env).0.unwrap_or(region.width),
    }
    .max(1)
}

fn day_data<'a>(
    date: CalendarDate,
    column: usize,
    layout: &Layout,
    sources: &Sources<'a>,
) -> Data<'a> {
    let entry = sources
        .calendar
        .and_then(|snapshot| snapshot.days.iter().find(|entry| entry.date == date));
    let holiday = sources.holidays.name(date);
    let weather = entry
        .and_then(|entry| entry.weather.as_deref())
        .filter(|value| !value.trim().is_empty());
    let events = entry.map(|entry| entry.events.as_slice()).unwrap_or(&[]);
    let today = sources.today;
    let holds = [
        (Test::Today, date == today),
        (Test::Past, date < today),
        (Test::Future, date > today),
        (Test::Saturday, date.is_saturday()),
        (Test::Sunday, date.is_sunday()),
        (Test::Holiday, holiday.is_some()),
        (Test::Weather, weather.is_some()),
        (Test::Events, !events.is_empty()),
        (Test::FirstColumn, column == 0),
        (Test::MonthStart, date.day == 1),
    ]
    .into_iter()
    .filter(|(_, holds)| *holds)
    .map(|(test, _)| test)
    .collect();
    Data {
        values: vec![
            ("day", date.day.to_string()),
            ("month", date.month.to_string()),
            ("weekday", WEEKDAYS[date.weekday_monday_zero()].to_owned()),
            ("holiday", holiday.unwrap_or("").to_owned()),
            ("temps", compact_temperatures(weather.unwrap_or(""))),
            ("weather", weather.unwrap_or("").to_owned()),
        ],
        holds,
        day_color: Some(if holiday.is_some() || date.is_sunday() {
            layout.holiday
        } else if date.is_saturday() {
            layout.saturday
        } else {
            layout.text
        }),
        events,
        ..Data::default()
    }
}

fn clock_data<'a>(clock: LocalDateTime) -> Data<'a> {
    let date = CalendarDate {
        year: clock.year,
        month: clock.month as u8,
        day: clock.day as u8,
    };
    let twelve = match clock.hour % 12 {
        0 => 12,
        hour => hour,
    };
    Data {
        values: vec![
            ("yyyy", format!("{:04}", clock.year)),
            ("yy", format!("{:02}", clock.year % 100)),
            ("M", clock.month.to_string()),
            ("MM", format!("{:02}", clock.month)),
            ("d", clock.day.to_string()),
            ("dd", format!("{:02}", clock.day)),
            ("ddd", WEEKDAYS[date.weekday_monday_zero()].to_owned()),
            ("H", clock.hour.to_string()),
            ("HH", format!("{:02}", clock.hour)),
            ("h", twelve.to_string()),
            ("hh", format!("{twelve:02}")),
            ("mm", format!("{:02}", clock.minute)),
            ("ampm", if clock.hour < 12 { "AM" } else { "PM" }.to_owned()),
        ],
        ..Data::default()
    }
}

fn sky_data<'a>(sky: &SkySettings, sources: &Sources<'a>) -> Data<'a> {
    let today = sources.today;
    let day_sky: Option<DaySky> = sources.calendar.and_then(|snapshot| {
        snapshot
            .days
            .iter()
            .find(|day| day.date == today)
            .and_then(|day| day.sky)
    });
    let age = moon::moon_age_at_local_noon(sources.clock);
    let time = |value: Option<(u8, u8)>| match value {
        Some((hour, minute)) => format!("{hour:02}:{minute:02}"),
        None => "--:--".to_owned(),
    };
    let rain = day_sky.and_then(|sky| sky.rain);
    Data {
        values: vec![
            (
                "rain",
                rain.map(|rain| format!("{rain}%"))
                    .unwrap_or_else(|| "--%".to_owned()),
            ),
            ("sunrise", time(day_sky.map(|sky| sky.sunrise))),
            ("sunset", time(day_sky.map(|sky| sky.sunset))),
            ("moon-age", format!("{age:.1}")),
            (
                "moon-name",
                moon::moon_phase_name(age, &sky.moon_names).to_owned(),
            ),
        ],
        holds: if rain.is_some_and(|rain| rain >= sky.rain_highlight_at) {
            vec![Test::RainHigh]
        } else {
            Vec::new()
        },
        moon_age: Some(age),
        ..Data::default()
    }
}

fn news_data(calendar: Option<&CalendarSnapshot>) -> Data<'_> {
    let headlines = calendar
        .map(|snapshot| snapshot.news.as_slice())
        .unwrap_or(&[]);
    let attribution = calendar.and_then(|snapshot| snapshot.weather_attribution.as_deref());
    let holds = [
        (Test::Stale, calendar.is_some_and(|snapshot| snapshot.stale)),
        (Test::Headlines, !headlines.is_empty()),
        (Test::Attribution, attribution.is_some()),
    ]
    .into_iter()
    .filter(|(_, holds)| *holds)
    .map(|(test, _)| test)
    .collect();
    Data {
        values: vec![("attribution", attribution.unwrap_or("").to_owned())],
        holds,
        headlines,
        ..Data::default()
    }
}

fn system_data<'a>(
    system: &SystemSettings,
    layout: &Layout,
    stats: &SystemStats,
) -> AppResult<Vec<Data<'a>>> {
    let item = |value: String, load: Option<u8>, label: String| {
        let mut holds = Vec::new();
        let mut level = None;
        if let Some(load) = load {
            holds.push(Test::Gauge);
            level = Some(if load >= system.critical_at {
                holds.extend([Test::Warning, Test::Critical]);
                layout.critical
            } else if load >= system.warning_at {
                holds.push(Test::Warning);
                layout.warning
            } else {
                layout.accent
            });
        }
        Data {
            values: vec![("value", value), ("label", label)],
            holds,
            level,
            percent: load,
            ..Data::default()
        }
    };
    let mut items = Vec::new();
    for kind in &system.items {
        match kind {
            SystemItem::Cpu => items.push(item(
                format!("{}%", stats.cpu_percent),
                Some(stats.cpu_percent),
                system.cpu_label.clone(),
            )),
            SystemItem::Memory => items.push(item(
                format!("{}%", stats.memory_percent),
                Some(stats.memory_percent),
                system.memory_label.clone(),
            )),
            SystemItem::Disks => {
                let shown = |letter: char| {
                    system
                        .drives
                        .as_ref()
                        .is_none_or(|drives| drives.contains(&letter))
                };
                for disk in stats.disks.iter().filter(|disk| shown(disk.letter)) {
                    items.push(item(
                        format_bytes(disk.free_bytes),
                        Some(disk.used_percent()),
                        fill_template(&system.disk_label, &[("drive", &disk.letter.to_string())])?,
                    ));
                }
            }
            SystemItem::Uptime => items.push(item(
                format_uptime(stats.uptime_seconds),
                None,
                system.uptime_label.clone(),
            )),
        }
    }
    Ok(items)
}

fn battery_data<'a>(
    device: &BluetoothBattery,
    warning_at: u8,
    critical_at: u8,
    layout: &Layout,
) -> Data<'a> {
    let mut holds = Vec::new();
    let level = if device.percent <= critical_at {
        holds.extend([Test::Warning, Test::Critical]);
        layout.critical
    } else if device.percent <= warning_at {
        holds.push(Test::Warning);
        layout.warning
    } else {
        layout.accent
    };
    Data {
        values: vec![
            ("value", format!("{}%", device.percent)),
            ("device", device.kind.key().to_owned()),
        ],
        holds,
        level: Some(level),
        percent: Some(device.percent),
        device: Some(device.kind),
        ..Data::default()
    }
}

/// "晴れ 12° / 7°" -> "12°/7°".
fn compact_temperatures(weather: &str) -> String {
    weather
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest)
        .unwrap_or("")
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

/// "215G", "1.2T".
fn format_bytes(bytes: u64) -> String {
    const GIB: u64 = 1 << 30;
    const TIB: u64 = 1 << 40;
    if bytes >= TIB {
        format!("{:.1}T", bytes as f64 / TIB as f64)
    } else {
        format!("{}G", bytes / GIB)
    }
}

/// "45m", "5h12m", "3d04h".
fn format_uptime(seconds: u64) -> String {
    let minutes = seconds / 60;
    let (days, hours, minutes) = (minutes / 1_440, minutes / 60 % 24, minutes % 60);
    if days > 0 {
        format!("{days}d{hours:02}h")
    } else if hours > 0 {
        format!("{hours}h{minutes:02}m")
    } else {
        format!("{minutes}m")
    }
}

/// The devices kept when not all fit: the lowest charges, in their order.
fn devices_to_show(batteries: &[BluetoothBattery], slots: usize) -> Vec<&BluetoothBattery> {
    let mut by_charge: Vec<usize> = (0..batteries.len()).collect();
    by_charge.sort_by_key(|&index| (batteries[index].percent, index));
    let mut kept: Vec<usize> = by_charge.into_iter().take(slots).collect();
    kept.sort_unstable();
    kept.into_iter().map(|index| &batteries[index]).collect()
}

fn visible_count(devices: usize, width: i32, slot_width: i32, gap: i32) -> usize {
    if slot_width <= 0 || width < slot_width {
        return 0;
    }
    devices.min(((width + gap) / (slot_width + gap)) as usize)
}

/// How many events to show and how many the "more" line counts, given the
/// limit and the lines that fit. The last line is kept for "more" whenever
/// not every event fits.
fn split_events(total: usize, max_events: usize, room: usize) -> (usize, usize) {
    if total <= max_events.min(room) {
        (total, 0)
    } else {
        let shown = max_events.min(room.saturating_sub(1));
        (shown, total - shown)
    }
}

/// Lines of `size` with `step` between their tops that fit in `height`.
fn lines_that_fit(height: i32, size: i32, step: i32) -> usize {
    if height < size || step < 1 {
        return 0;
    }
    ((height - size) / step + 1) as usize
}

/// A component's outermost box does not change between drawings (it is
/// the same for every day of a week), so its plain outline goes to the
/// static layer; everything else is drawn each time.
fn draw_body(
    canvas: &mut Canvas,
    body: &Element,
    region: PixelRegion,
    env: Env,
    pass: Pass,
) -> AppResult<()> {
    if let ElementKind::Box(element) = &body.kind {
        if body.show_if.is_empty() {
            if pass.draws_static() {
                draw_frame(canvas, element, region, env, element.stroke, element.fill);
            }
            if pass.draws_dynamic() {
                draw_box(canvas, element, region, env, true)?;
            }
            return Ok(());
        }
    }
    if pass.draws_dynamic() {
        draw(canvas, body, region, env)?;
    }
    Ok(())
}

fn draw(canvas: &mut Canvas, element: &Element, region: PixelRegion, env: Env) -> AppResult<()> {
    if region.width < 1 || region.height < 1 || !env.data.shows(element) {
        return Ok(());
    }
    match &element.kind {
        ElementKind::Box(element) => draw_box(canvas, element, region, env, false)?,
        ElementKind::Stack(stack) => {
            let children = visible(&stack.children, env);
            let regions = arrange(
                &children,
                region,
                stack.direction,
                env.length(stack.gap),
                stack.align,
                stack.justify,
                env,
            );
            for (child, child_region) in children.iter().zip(regions) {
                draw(canvas, child, child_region, env)?;
            }
        }
        ElementKind::Text(text) => {
            let value = env.data.fill(&text.value)?;
            if !value.is_empty() {
                let align = match text.align {
                    Align::Start => TextAlign::Left,
                    Align::Center => TextAlign::Center,
                    Align::End => TextAlign::Right,
                };
                let face = text.font.unwrap_or(canvas.text_face);
                canvas.styled_text(
                    region.x,
                    region.y,
                    region.width,
                    env.pixels(text.size),
                    env.color(text.color),
                    &value,
                    TextStyle {
                        face,
                        weight: text.font_weight,
                        align,
                    },
                )?;
            }
        }
        ElementKind::Digits(digits) => {
            let value = env.data.fill(&digits.value)?;
            let mut scale = env.digit_scale(digits.size);
            while digits.shrink && scale > 1 && Canvas::text_width(&value, scale) > region.width {
                scale -= 1;
            }
            let width = Canvas::text_width(&value, scale);
            let x = match digits.align {
                Align::Start => region.x,
                Align::Center => region.x + (region.width - width) / 2,
                Align::End => region.x + region.width - width,
            };
            let y = region.y + region.height - 7 * scale;
            canvas.text(x, y, &value, scale, env.color(digits.color));
        }
        ElementKind::Icon(icon) => {
            let size = env.pixels(icon.size).min(region.width).min(region.height);
            let x = region.x + (region.width - size) / 2;
            let y = region.y + (region.height - size) / 2;
            let value = env.data.fill(&icon.value)?;
            let layers = match icon.kind {
                IconKind::Weather => weather_icon::icon_for_weather(&value)
                    .map(|kind| weather_icon::layers(kind, &env.layout.icons)),
                IconKind::Device => DeviceKind::from_key(value.trim())
                    .or(env.data.device)
                    .map(|kind| device_icon::layers(kind, env.layout.text, env.layout.background)),
            };
            if let Some(layers) = layers {
                canvas.paint_icon(x, y, size, &layers);
            }
        }
        ElementKind::Bar(bar) => {
            let height = env.pixels(bar.size).max(3).min(region.height);
            let y = region.y + (region.height - height) / 2;
            canvas.rect(region.x, y, region.width, height, env.color(bar.track));
            if let Some(percent) = env.data.percent {
                let filled = region.width * i32::from(percent.min(100)) / 100;
                canvas.rect(region.x, y, filled, height, env.color(bar.color));
            }
        }
        ElementKind::Line(line) => {
            canvas.rect(
                region.x,
                region.y,
                region.width,
                region.height,
                env.color(line.color),
            );
        }
        ElementKind::Moon(moon_element) => {
            if let Some(age) = env.data.moon_age {
                let diameter = env
                    .pixels(moon_element.size)
                    .min(region.width)
                    .min(region.height);
                let dark = moon_element.dark.map_or_else(
                    || env.faded(mix(env.layout.background, env.layout.muted, 1, 3)),
                    |color| env.color(color),
                );
                let light = moon_element.light.map_or_else(
                    || env.faded(env.layout.icons.moon),
                    |color| env.color(color),
                );
                moon::draw_moon(
                    canvas,
                    (region.x + region.width / 2) as f32,
                    (region.y + region.height / 2) as f32,
                    (diameter / 2) as f32,
                    age,
                    dark,
                    light,
                );
            }
        }
        ElementKind::Events(events) => {
            let size = env.pixels(events.size);
            let step = size + env.length(events.line_gap);
            let room = lines_that_fit(region.height, size, step);
            let list = env.data.events;
            let limit = events.max.map_or(usize::MAX, |max| max as usize);
            let (shown, hidden) = split_events(list.len(), limit, room);
            let mut y = region.y;
            for event in list.iter().take(shown) {
                canvas.system_text(
                    region.x,
                    y,
                    region.width,
                    size,
                    env.color(events.color),
                    event,
                )?;
                y += step;
            }
            if hidden > 0 {
                let more = fill_template(&events.more, &[("n", &hidden.to_string())])?;
                canvas.system_text(
                    region.x,
                    y,
                    region.width,
                    size,
                    env.color(events.more_color),
                    &more,
                )?;
            }
        }
        ElementKind::Headlines(headlines) => {
            let size = env.pixels(headlines.size);
            let list = env.data.headlines;
            if list.is_empty() {
                if !headlines.empty.is_empty() && size <= region.height {
                    canvas.system_text(
                        region.x,
                        region.y,
                        region.width,
                        size,
                        env.color(headlines.empty_color),
                        &headlines.empty,
                    )?;
                }
                return Ok(());
            }
            let line_gap = env.length(headlines.line_gap);
            let step = size + line_gap;
            let rows = lines_that_fit(region.height, size, step);
            let columns = i32::from(headlines.columns.max(1));
            let column_gap = env.length(headlines.column_gap);
            let column_width = ((region.width - column_gap * (columns - 1)) / columns).max(1);
            let limit = headlines.max.map_or(usize::MAX, |max| max as usize);
            let shown = list.len().min(limit).min(rows * columns as usize);
            let rows = shown.div_ceil(columns as usize).max(1);
            if let Some(divider) = headlines.divider {
                for column in 1..columns {
                    canvas.rect(
                        region.x + column * (column_width + column_gap) - column_gap / 2,
                        region.y,
                        1,
                        rows as i32 * step - line_gap,
                        env.color(divider),
                    );
                }
            }
            for (index, headline) in list.iter().take(shown).enumerate() {
                let column = (index / rows) as i32;
                let row = (index % rows) as i32;
                canvas.system_text(
                    region.x + column * (column_width + column_gap),
                    region.y + row * step,
                    column_width,
                    size,
                    env.color(headlines.color),
                    headline,
                )?;
            }
        }
        ElementKind::Spacer(_) => {}
    }
    Ok(())
}

/// Stroke, fill and fade after the box's `<when>`s, and whether a `<when>`
/// changed the stroke or fill.
fn box_state(element: &BoxElement, env: Env) -> (Option<Color>, Option<Color>, Option<u8>, bool) {
    let mut stroke = element.stroke;
    let mut fill = element.fill;
    let mut fade = None;
    let mut changed = false;
    for when in &element.whens {
        if env.data.holds(when.test) {
            if when.stroke.is_some() {
                stroke = when.stroke;
                changed = true;
            }
            if when.fill.is_some() {
                fill = when.fill;
                changed = true;
            }
            if when.fade.is_some() {
                fade = when.fade;
            }
        }
    }
    (stroke, fill, fade, changed)
}

/// `frame_drawn`: the box's plain frame is already there (static layer).
fn draw_box(
    canvas: &mut Canvas,
    element: &BoxElement,
    region: PixelRegion,
    env: Env,
    frame_drawn: bool,
) -> AppResult<()> {
    let (stroke, fill, fade, changed) = box_state(element, env);
    if !frame_drawn || changed {
        draw_frame(canvas, element, region, env, stroke, fill);
    }
    let mut inner_env = env;
    if let Some(percent) = fade {
        let toward = fill.map_or(env.layout.background, |fill| env.color(fill));
        inner_env.fade = Some((toward, percent));
    }
    let inner = inset(region, env.length(element.padding));
    let children = visible(&element.children, inner_env);
    let regions = arrange(
        &children,
        inner,
        Direction::Column,
        env.length(element.gap),
        Align::Start,
        Align::Start,
        inner_env,
    );
    for (child, child_region) in children.iter().zip(regions) {
        draw(canvas, child, child_region, inner_env)?;
    }
    Ok(())
}

fn draw_frame(
    canvas: &mut Canvas,
    element: &BoxElement,
    region: PixelRegion,
    env: Env,
    stroke: Option<Color>,
    fill: Option<Color>,
) {
    let border = match element.border {
        Some(border) => env.length(border),
        None => frame_width(env.canvas_height),
    };
    let PixelRegion {
        x,
        y,
        width,
        height,
    } = region;
    match (stroke, fill) {
        (Some(stroke), Some(fill)) if border > 0 => canvas.frame(
            x,
            y,
            width,
            height,
            border,
            env.color(stroke),
            env.color(fill),
        ),
        (Some(stroke), None) if border > 0 => {
            canvas.outline(x, y, width, height, border, env.color(stroke))
        }
        (_, Some(fill)) => canvas.frame(x, y, width, height, 0, env.color(fill), env.color(fill)),
        _ => {}
    }
}

fn visible<'a>(children: &'a [Element], env: Env) -> Vec<&'a Element> {
    children
        .iter()
        .filter(|child| env.data.shows(child))
        .collect()
}

fn inset(region: PixelRegion, by: i32) -> PixelRegion {
    PixelRegion {
        x: region.x + by,
        y: region.y + by,
        width: (region.width - by * 2).max(0),
        height: (region.height - by * 2).max(0),
    }
}

/// Natural width and height, where an element has one.
fn measure(element: &Element, env: Env) -> (Option<i32>, Option<i32>) {
    match &element.kind {
        ElementKind::Text(text) => (None, Some(env.pixels(text.size))),
        ElementKind::Digits(digits) => {
            let value = env.data.fill(&digits.value).unwrap_or_default();
            let scale = env.digit_scale(digits.size);
            (Some(Canvas::text_width(&value, scale)), Some(7 * scale))
        }
        ElementKind::Icon(icon) => {
            let size = env.pixels(icon.size);
            (Some(size), Some(size))
        }
        ElementKind::Moon(moon) => {
            let size = env.pixels(moon.size);
            (Some(size), Some(size))
        }
        ElementKind::Bar(bar) => (
            bar.length.map(|length| env.length(length)),
            Some(env.pixels(bar.size).max(3)),
        ),
        ElementKind::Line(line) => {
            let size = line.size.map_or(1, |size| env.length(size).max(1));
            (Some(size), Some(size))
        }
        ElementKind::Events(_) | ElementKind::Headlines(_) => (None, None),
        ElementKind::Spacer(size) => {
            let size = size.map(|size| env.length(size));
            (size, size)
        }
        ElementKind::Stack(stack) => measure_stack(
            &visible(&stack.children, env),
            stack.direction,
            env.length(stack.gap),
            0,
            env,
        ),
        ElementKind::Box(element) => measure_stack(
            &visible(&element.children, env),
            Direction::Column,
            env.length(element.gap),
            env.length(element.padding),
            env,
        ),
    }
}

fn measure_stack(
    children: &[&Element],
    direction: Direction,
    gap: i32,
    padding: i32,
    env: Env,
) -> (Option<i32>, Option<i32>) {
    let sizes: Vec<_> = children
        .iter()
        .map(|child| (child.weight.is_some(), measure(child, env)))
        .collect();
    let along = |size: (Option<i32>, Option<i32>)| match direction {
        Direction::Row => size.0,
        Direction::Column => size.1,
    };
    let across = |size: (Option<i32>, Option<i32>)| match direction {
        Direction::Row => size.1,
        Direction::Column => size.0,
    };
    let main = sizes
        .iter()
        .map(|(weighted, size)| if *weighted { None } else { along(*size) })
        .sum::<Option<i32>>()
        .map(|sum| sum + gap * (children.len() as i32 - 1).max(0) + padding * 2);
    let cross = sizes
        .iter()
        .map(|(_, size)| across(*size))
        .collect::<Option<Vec<_>>>()
        .map(|sizes| sizes.into_iter().max().unwrap_or(0) + padding * 2);
    match direction {
        Direction::Row => (main, cross),
        Direction::Column => (cross, main),
    }
}

/// Places children along `direction`: natural sizes first, the rest of the
/// space shared by weight (an element without a natural size counts as
/// weight 1).
fn arrange(
    children: &[&Element],
    region: PixelRegion,
    direction: Direction,
    gap: i32,
    align: Align,
    justify: Align,
    env: Env,
) -> Vec<PixelRegion> {
    if children.is_empty() {
        return Vec::new();
    }
    let (main_size, cross_size) = match direction {
        Direction::Row => (region.width, region.height),
        Direction::Column => (region.height, region.width),
    };
    let natural: Vec<_> = children
        .iter()
        .map(|child| {
            let (width, height) = measure(child, env);
            match direction {
                Direction::Row => (width, height),
                Direction::Column => (height, width),
            }
        })
        .collect();
    let gaps = gap * (children.len() as i32 - 1);
    let mut flexible: Vec<Option<u32>> = children
        .iter()
        .zip(&natural)
        .map(|(child, (main, _))| match (child.weight, main) {
            (Some(weight), _) => Some(weight),
            (None, None) => Some(1),
            (None, Some(_)) => None,
        })
        .collect();
    let fixed = |flexible: &[Option<u32>]| -> i32 {
        flexible
            .iter()
            .zip(&natural)
            .filter(|(weight, _)| weight.is_none())
            .map(|(_, (main, _))| main.unwrap_or(0))
            .sum()
    };
    // Bitmap characters that do not fit give way and shrink when drawn.
    if fixed(&flexible) + gaps > main_size {
        for (weight, child) in flexible.iter_mut().zip(children) {
            if weight.is_none()
                && matches!(&child.kind, ElementKind::Digits(digits) if digits.shrink)
            {
                *weight = Some(1);
            }
        }
    }
    let free = (main_size - gaps - fixed(&flexible)).max(0);
    let weights: Vec<u32> = flexible.iter().filter_map(|weight| *weight).collect();
    let mut shares = share(free, &weights).into_iter();
    let mut position = if weights.is_empty() {
        match justify {
            Align::Start => 0,
            Align::Center => free / 2,
            Align::End => free,
        }
    } else {
        0
    };
    let mut regions = Vec::with_capacity(children.len());
    for ((child, (main, cross)), weight) in children.iter().zip(&natural).zip(&flexible) {
        let length = match weight {
            Some(_) => shares.next().unwrap_or(0),
            None => main.unwrap_or(0),
        };
        // Boxes, stacks and lines fill the cross direction; text and
        // digits align themselves inside a column's full width.
        let fills_across =
            matches!(
                child.kind,
                ElementKind::Box(_) | ElementKind::Stack(_) | ElementKind::Line(_)
            ) || (matches!(child.kind, ElementKind::Text(_) | ElementKind::Digits(_))
                && direction == Direction::Column);
        let (cross_start, cross_length) = match cross {
            Some(cross) if !fills_across => {
                let cross = (*cross).min(cross_size);
                let start = match align {
                    Align::Start => 0,
                    Align::Center => (cross_size - cross) / 2,
                    Align::End => cross_size - cross,
                };
                (start, cross)
            }
            _ => (0, cross_size),
        };
        if length < 0 {
            // A negative spacer: what follows starts this much earlier.
            regions.push(PixelRegion {
                width: 0,
                height: 0,
                ..region
            });
            position = (position + length + gap).max(0);
            continue;
        }
        let length = length.min(main_size - position).max(0);
        regions.push(match direction {
            Direction::Row => PixelRegion {
                x: region.x + position,
                y: region.y + cross_start,
                width: length,
                height: cross_length,
            },
            Direction::Column => PixelRegion {
                x: region.x + cross_start,
                y: region.y + position,
                width: cross_length,
                height: length,
            },
        });
        position += length + gap;
    }
    regions
}

/// Splits `total` by `weights`, rounding cumulatively so the parts add up.
fn share(total: i32, weights: &[u32]) -> Vec<i32> {
    let sum: u64 = weights.iter().map(|&weight| u64::from(weight)).sum();
    if sum == 0 {
        return vec![0; weights.len()];
    }
    let total = total.max(0) as u64;
    let mut cumulative = 0u64;
    let mut start = 0i32;
    weights
        .iter()
        .map(|&weight| {
            cumulative += u64::from(weight);
            let end = ((total * cumulative + sum / 2) / sum) as i32;
            let part = end - start;
            start = end;
            part
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        compact_temperatures, devices_to_show, format_bytes, format_uptime, lines_that_fit, share,
        split_events, visible_count,
    };
    use crate::devices::DeviceKind;
    use crate::platform::bluetooth_battery::BluetoothBattery;

    #[test]
    fn shares_add_up_and_follow_the_weights() {
        assert_eq!(share(100, &[2, 2, 2, 2, 2, 1, 1]).iter().sum::<i32>(), 100);
        assert_eq!(share(12, &[2, 1]), vec![8, 4]);
        assert_eq!(share(10, &[1, 1, 1]), vec![3, 4, 3]);
    }

    #[test]
    fn temperatures_lose_the_condition_and_spaces() {
        assert_eq!(compact_temperatures("晴れ 12° / 7°"), "12°/7°");
        assert_eq!(compact_temperatures("晴れ"), "");
    }

    #[test]
    fn values_fit_five_bitmap_characters() {
        assert_eq!(format_uptime(59), "0m");
        assert_eq!(format_uptime(45 * 60), "45m");
        assert_eq!(format_uptime(5 * 3_600 + 2 * 60), "5h02m");
        assert_eq!(format_uptime(3 * 86_400 + 4 * 3_600), "3d04h");
        assert_eq!(format_bytes(215 << 30), "215G");
        assert_eq!(format_bytes(1_288_490_188_800), "1.2T");
    }

    #[test]
    fn events_fill_the_room_and_keep_a_line_for_the_rest() {
        assert_eq!(split_events(3, 5, 7), (3, 0));
        assert_eq!(split_events(5, 2, 7), (2, 3));
        assert_eq!(split_events(3, 5, 2), (1, 2));
        assert_eq!(split_events(2, 5, 2), (2, 0));
        assert_eq!(split_events(2, 5, 0), (0, 2));
        // Lines at 0, 15, 30; a fourth would end past 49.
        assert_eq!(lines_that_fit(49, 11, 15), 3);
        assert_eq!(lines_that_fit(10, 11, 15), 0);
    }

    #[test]
    fn the_lowest_batteries_stay_when_slots_run_out() {
        let batteries: Vec<BluetoothBattery> = [
            ("ヘッドホン", 86, DeviceKind::Headphones),
            ("キーボード", 72, DeviceKind::Keyboard),
            ("マウス", 15, DeviceKind::Mouse),
            ("コントローラー", 100, DeviceKind::Gamepad),
            ("その他", 55, DeviceKind::Other),
        ]
        .into_iter()
        .map(|(name, percent, kind)| BluetoothBattery {
            name: name.to_owned(),
            percent,
            kind,
        })
        .collect();
        let names = |slots| {
            devices_to_show(&batteries, slots)
                .iter()
                .map(|battery| battery.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(5).len(), 5);
        // Order stays as given; the 100% and 86% devices give way.
        assert_eq!(names(3), ["キーボード", "マウス", "その他"]);
        assert_eq!(names(0), Vec::<&str>::new());
        assert_eq!(visible_count(5, 300, 60, 20), 4);
        assert_eq!(visible_count(5, 299, 60, 20), 3);
        assert_eq!(visible_count(2, 50, 60, 20), 0);
    }
}
