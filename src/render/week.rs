//! One calendar week: seven day cells with date, holiday, weather and events.

use super::canvas::{corner_radius, draw_calendar_line, percentage_pixels, Canvas};
use super::weather_icon;
use crate::calendar::CalendarDate;
use crate::data::CalendarSnapshot;
use crate::layout::{Layout, PixelRegion, WeekLayout};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_week(
    canvas: &mut Canvas,
    week_region: PixelRegion,
    padding: i32,
    layout: &Layout,
    week: &WeekLayout,
    dates: &[CalendarDate],
    today: CalendarDate,
    calendar: Option<&CalendarSnapshot>,
    canvas_height: i32,
) -> AppResult<()> {
    let week_index = usize::from(week.offset);
    let is_current_week = week_index == 0;
    let column_gap = (week_region.width / 240).clamp(4, 12);
    let column_width = ((week_region.width - column_gap * 6).max(7) / 7).max(1);
    let date_font = percentage_pixels(week.date_size, canvas_height);
    let info_font = percentage_pixels(week.detail_size, canvas_height);
    let cell_y = week_region.y;
    let cell_height = week_region.height.max(1);
    for column in 0..7 {
        let date = dates[week_index * 7 + column];
        let x = week_region.x + column as i32 * (column_width + column_gap);
        let day =
            calendar.and_then(|snapshot| snapshot.days.iter().find(|entry| entry.date == date));
        let is_today = date == today;
        let cell_color = if is_today {
            [39, 62, 69]
        } else if is_current_week {
            layout.panel
        } else {
            [25, 35, 50]
        };
        let radius = corner_radius(canvas_height).min(column_width / 24).max(3);
        if is_today {
            // Today: a thin accent outline around the cell.
            let border = (canvas_height / 540).max(2);
            canvas.round_rect(x, cell_y, column_width, cell_height, radius, layout.accent);
            canvas.round_rect(
                x + border,
                cell_y + border,
                column_width - border * 2,
                cell_height - border * 2,
                radius - border,
                cell_color,
            );
        } else {
            canvas.round_rect(x, cell_y, column_width, cell_height, radius, cell_color);
        }

        let text_x = x + padding;
        let text_width = (column_width - padding * 2).max(1);
        let mut text_y = cell_y + padding;
        let text_bottom = cell_y + cell_height - padding;
        let holiday = date.holiday_name();
        let day_color = if holiday.is_some() || date.is_sunday() {
            layout.holiday
        } else if date.is_saturday() {
            layout.saturday
        } else {
            layout.text
        };
        // Past days fade toward the cell color but keep their weekday hue.
        let fade = |color: [u8; 3]| -> [u8; 3] {
            if date < today {
                std::array::from_fn(|channel| {
                    ((u16::from(color[channel]) * 11 + u16::from(cell_color[channel]) * 9) / 20)
                        as u8
                })
            } else {
                color
            }
        };
        // Bitmap-digit date, like the clock. Weekdays are left to the date
        // colors (red Sunday, blue Saturday). Where a row starts or a month
        // begins, a small "12/" sits before the day, sharing its baseline.
        let number_font = date_font * 8 / 5;
        let scale = (number_font * 9 / 10 / 7).max(1);
        let digits_top = text_y + (number_font - 7 * scale) / 2;
        let mut day_x = text_x;
        if column == 0 || date.day == 1 {
            let month_scale = (scale * 2 / 3).max(1);
            let month = format!("{}/", date.month);
            canvas.text(
                day_x,
                digits_top + 7 * (scale - month_scale),
                &month,
                month_scale,
                fade(day_color),
            );
            day_x += month.chars().count() as i32 * 6 * month_scale;
        }
        canvas.text(
            day_x,
            digits_top,
            &date.day.to_string(),
            scale,
            fade(day_color),
        );
        text_y += number_font + 6;
        if let Some(name) = holiday {
            draw_calendar_line(
                canvas,
                text_x,
                &mut text_y,
                text_width,
                text_bottom,
                info_font,
                fade(layout.holiday),
                name,
            )?;
        }

        // Weather sits in the bottom-right corner so dates and events line
        // up across the week whether or not a forecast exists. The week
        // after next is too far out for a forecast.
        let weather = day
            .and_then(|entry| entry.weather.as_deref())
            .filter(|value| week.offset < 2 && !value.trim().is_empty());
        if let Some(weather) = weather {
            draw_weather_corner(
                canvas,
                text_x,
                text_width,
                text_bottom,
                info_font,
                fade(layout.accent),
                weather,
            )?;
        }
        let text_bottom = if week.offset < 2 {
            text_bottom - weather_corner_height(info_font)
        } else {
            text_bottom
        };

        let mut line = |canvas: &mut Canvas, font: i32, color: [u8; 3], text: &str| {
            draw_calendar_line(
                canvas,
                text_x,
                &mut text_y,
                text_width,
                text_bottom,
                font,
                color,
                text,
            )
        };
        let max_events = usize::from(week.max_events);
        match day {
            Some(entry) if !entry.events.is_empty() => {
                for event in entry.events.iter().take(max_events) {
                    line(canvas, info_font, layout.text, event)?;
                }
                let hidden_count = entry.events.len().saturating_sub(max_events);
                if hidden_count > 0 {
                    line(
                        canvas,
                        info_font,
                        layout.muted,
                        &format!("ほか{hidden_count}件"),
                    )?;
                }
            }
            // An empty cell already says "nothing planned".
            _ => {}
        }
    }
    Ok(())
}

fn weather_icon_size(font_height: i32) -> i32 {
    (font_height * 2).max(14)
}

/// Height kept free at the bottom of a cell for the weather corner.
fn weather_corner_height(font_height: i32) -> i32 {
    weather_icon_size(font_height) + 4
}

/// Weather icon with the temperatures to its left, e.g. 9° / 5° [icon],
/// right-aligned on the cell's bottom edge. Unknown conditions keep their
/// text.
fn draw_weather_corner(
    canvas: &mut Canvas,
    x: i32,
    width: i32,
    bottom: i32,
    font_height: i32,
    color: [u8; 3],
    weather: &str,
) -> AppResult<()> {
    let icon_size = weather_icon_size(font_height);
    let top = bottom - icon_size;
    let text_y = top + (icon_size - font_height) / 2 - 2;
    let Some(icon) = weather_icon::icon_for_weather(weather) else {
        return canvas.system_text_right(x, text_y, width, font_height, color, weather);
    };
    let icon_x = x + width - icon_size;
    if icon_x < x {
        return Ok(());
    }
    weather_icon::draw(
        &mut canvas.pixels,
        canvas.width,
        canvas.height,
        icon_x,
        top,
        icon_size,
        icon,
    );
    let temperatures = weather
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest.trim())
        .unwrap_or("");
    canvas.system_text_right(
        x,
        text_y,
        (icon_x - icon_size / 4 - x).max(1),
        font_height,
        color,
        temperatures,
    )
}
