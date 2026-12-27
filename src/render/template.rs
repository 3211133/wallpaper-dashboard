//! Draws components whose inside is written in the layout XML
//! (layout::template).

use super::canvas::{frame_width, mix, percentage_pixels, Canvas, TextAlign};
use super::week::split_events;
use super::{weather_icon, Pass};
use crate::calendar::{CalendarDate, Holidays};
use crate::data::CalendarSnapshot;
use crate::layout::template::{
    Align, BoxElement, Color, ColorBase, Condition, DaysLayout, Element, ElementKind, Padding, Test,
};
use crate::layout::{fill_template, Direction, Layout, PixelRegion};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

/// What one day cell knows about its day.
struct Day<'a> {
    date: CalendarDate,
    today: CalendarDate,
    column: usize,
    holiday: Option<&'a str>,
    weather: Option<&'a str>,
    events: &'a [String],
}

impl Day<'_> {
    fn holds(&self, condition: Condition) -> bool {
        let value = match condition.test {
            Test::Today => self.date == self.today,
            Test::Past => self.date < self.today,
            Test::Future => self.date > self.today,
            Test::Saturday => self.date.is_saturday(),
            Test::Sunday => self.date.is_sunday(),
            Test::Holiday => self.holiday.is_some(),
            Test::Weather => self.weather.is_some(),
            Test::Events => !self.events.is_empty(),
            Test::FirstColumn => self.column == 0,
            Test::MonthStart => self.date.day == 1,
        };
        value != condition.negated
    }

    fn shows(&self, element: &Element) -> bool {
        element.show_if.is_empty()
            || element
                .show_if
                .iter()
                .any(|&condition| self.holds(condition))
    }

    fn fill(&self, template: &str) -> AppResult<String> {
        let day = self.date.day.to_string();
        let month = self.date.month.to_string();
        let temps = compact_temperatures(self.weather.unwrap_or(""));
        Ok(fill_template(
            template,
            &[
                ("day", &day),
                ("month", &month),
                ("weekday", WEEKDAYS[self.date.weekday_monday_zero()]),
                ("holiday", self.holiday.unwrap_or("")),
                ("temps", &temps),
                ("weather", self.weather.unwrap_or("")),
            ],
        )?)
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

/// Everything colors and sizes depend on.
#[derive(Clone, Copy)]
struct Env<'a> {
    layout: &'a Layout,
    canvas_height: i32,
    inner_padding: i32,
    day: &'a Day<'a>,
    /// Everything drawn fades this many percent toward this color.
    fade: Option<([u8; 3], u8)>,
}

impl Env<'_> {
    fn pixels(&self, length: u32) -> i32 {
        percentage_pixels(length, self.canvas_height)
    }

    /// A length that may be zero (gaps, padding).
    fn space(&self, length: u32) -> i32 {
        if length == 0 {
            0
        } else {
            self.pixels(length)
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
            ColorBase::DayColor => {
                if self.day.holiday.is_some() || self.day.date.is_sunday() {
                    layout.holiday
                } else if self.day.date.is_saturday() {
                    layout.saturday
                } else {
                    layout.text
                }
            }
            ColorBase::Rgb(rgb) => rgb,
        };
        let mixed = match color.percent {
            Some(percent) => mix(layout.background, base, u16::from(percent), 100),
            None => base,
        };
        match self.fade {
            Some((toward, percent)) => mix(mixed, toward, u16::from(percent), 100),
            None => mixed,
        }
    }

    /// Scale of bitmap characters `size` high.
    fn digit_scale(&self, size: u32) -> i32 {
        (self.pixels(size) / 7).max(1)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_days(
    canvas: &mut Canvas,
    region: PixelRegion,
    inner_padding: i32,
    layout: &Layout,
    days: &DaysLayout,
    dates: &[CalendarDate],
    today: CalendarDate,
    calendar: Option<&CalendarSnapshot>,
    holidays: &Holidays,
    canvas_height: i32,
    pass: Pass,
) -> AppResult<()> {
    let count = i32::from(days.day_count);
    if region.width < count {
        return Err("<days> region is too narrow for its day count".into());
    }
    let gap = match days.gap {
        Some(0) => 0,
        Some(gap) => percentage_pixels(gap, canvas_height),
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
    let cells = share(region.width - gap * (count - 1), &weights);
    let component = canvas.order.0;
    let mut x = region.x;
    for (column, width) in cells.into_iter().enumerate() {
        canvas.set_order((component, column + 1));
        let cell = PixelRegion {
            x,
            y: region.y,
            width,
            height: region.height,
        };
        x += width + gap;
        let date = dates[usize::from(days.week) * 7 + usize::from(days.day_offset) + column];
        let entry =
            calendar.and_then(|snapshot| snapshot.days.iter().find(|entry| entry.date == date));
        let day = Day {
            date,
            today,
            column,
            holiday: holidays.name(date),
            weather: entry
                .and_then(|entry| entry.weather.as_deref())
                .filter(|value| !value.trim().is_empty()),
            events: entry.map(|entry| entry.events.as_slice()).unwrap_or(&[]),
        };
        let env = Env {
            layout,
            canvas_height,
            inner_padding,
            day: &day,
            fade: None,
        };
        if width < 1 {
            continue;
        }
        draw_cell(canvas, &days.cell, cell, env, pass)?;
    }
    Ok(())
}

/// The cell's own box outline does not depend on the day, so it goes to
/// the static layer; everything else is drawn each time.
fn draw_cell(
    canvas: &mut Canvas,
    cell: &Element,
    region: PixelRegion,
    env: Env,
    pass: Pass,
) -> AppResult<()> {
    if let ElementKind::Box(element) = &cell.kind {
        if cell.show_if.is_empty() {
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
        draw(canvas, cell, region, env)?;
    }
    Ok(())
}

fn draw(canvas: &mut Canvas, element: &Element, region: PixelRegion, env: Env) -> AppResult<()> {
    if region.width < 1 || region.height < 1 || !env.day.shows(element) {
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
                env.space(stack.gap),
                stack.align,
                stack.justify,
                env,
            );
            for (child, child_region) in children.iter().zip(regions) {
                draw(canvas, child, child_region, env)?;
            }
        }
        ElementKind::Text(text) => {
            let value = env.day.fill(&text.value)?;
            if !value.is_empty() {
                let size = env.pixels(text.size);
                let align = match text.align {
                    Align::Start => TextAlign::Left,
                    Align::Center => TextAlign::Center,
                    Align::End => TextAlign::Right,
                };
                canvas.aligned_text(
                    region.x,
                    region.y,
                    region.width,
                    size,
                    env.color(text.color),
                    &value,
                    align,
                )?;
            }
        }
        ElementKind::Digits(digits) => {
            let value = env.day.fill(&digits.value)?;
            let mut scale = env.digit_scale(digits.size);
            while scale > 1 && Canvas::text_width(&value, scale) > region.width {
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
            let value = env.day.fill(&icon.value)?;
            if let Some(kind) = weather_icon::icon_for_weather(&value) {
                let size = env.pixels(icon.size).min(region.width).min(region.height);
                canvas.paint_icon(
                    region.x + (region.width - size) / 2,
                    region.y + (region.height - size) / 2,
                    size,
                    &weather_icon::layers(kind, &env.layout.icons),
                );
            }
        }
        ElementKind::Events(events) => {
            let size = env.pixels(events.size);
            let step = size + env.space(events.line_gap);
            let bottom = region.y + region.height;
            let mut room = 0;
            while region.y + room as i32 * step + size <= bottom {
                room += 1;
            }
            let list = env.day.events;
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
        ElementKind::Spacer(_) => {}
    }
    Ok(())
}

/// Stroke, fill and fade after the box's `<when>`s.
fn box_state(element: &BoxElement, env: Env) -> (Option<Color>, Option<Color>, Option<u8>, bool) {
    let mut stroke = element.stroke;
    let mut fill = element.fill;
    let mut fade = None;
    let mut changed = false;
    for when in &element.whens {
        if env.day.holds(when.test) {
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
    let padding = match element.padding {
        Padding::Inner => env.inner_padding,
        Padding::Length(length) => env.space(length),
    };
    let inner = inset(region, padding);
    let children = visible(&element.children, inner_env);
    let regions = arrange(
        &children,
        inner,
        Direction::Column,
        env.space(element.gap),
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
        Some(0) => 0,
        Some(border) => env.pixels(border),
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
        .filter(|child| env.day.shows(child))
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
            let value = env.day.fill(&digits.value).unwrap_or_default();
            let scale = env.digit_scale(digits.size);
            (Some(Canvas::text_width(&value, scale)), Some(7 * scale))
        }
        ElementKind::Icon(icon) => {
            let size = env.pixels(icon.size);
            (Some(size), Some(size))
        }
        ElementKind::Events(_) => (None, None),
        ElementKind::Spacer(size) => {
            let size = size.map(|size| env.space(size));
            (size, size)
        }
        ElementKind::Stack(stack) => measure_stack(
            &visible(&stack.children, env),
            stack.direction,
            env.space(stack.gap),
            0,
            env,
        ),
        ElementKind::Box(element) => {
            let padding = match element.padding {
                Padding::Inner => env.inner_padding,
                Padding::Length(length) => env.space(length),
            };
            measure_stack(
                &visible(&element.children, env),
                Direction::Column,
                env.space(element.gap),
                padding,
                env,
            )
        }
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
            if weight.is_none() && matches!(child.kind, ElementKind::Digits(_)) {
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
        // Boxes and stacks fill the cross direction and place their own
        // children; text and digits align themselves inside a column's
        // full width.
        let own_align = matches!(child.kind, ElementKind::Box(_) | ElementKind::Stack(_))
            || (matches!(child.kind, ElementKind::Text(_) | ElementKind::Digits(_))
                && direction == Direction::Column);
        let (cross_start, cross_length) = match cross {
            Some(cross) if !own_align => {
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
    use super::{compact_temperatures, share};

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
}
