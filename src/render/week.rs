//! One calendar week: seven day cells with date, holiday, weather and events.

use super::canvas::{draw_calendar_line, frame_width, mix, percentage_pixels, Canvas};
use super::weather_icon;
use super::Pass;
use crate::calendar::{CalendarDate, Holidays};
use crate::data::CalendarSnapshot;
use crate::layout::{fill_template, Layout, PixelRegion, WeekLayout};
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
    holidays: &Holidays,
    canvas_height: i32,
    pass: Pass,
) -> AppResult<()> {
    let week_index = usize::from(week.offset);
    let is_current_week = week_index == 0;
    let day_count = i32::from(week.day_count);
    if week_region.width < day_count {
        return Err("calendar region is too narrow for its day count".into());
    }
    let column_gap = if day_count == 1 {
        0
    } else {
        (week_region.width / 240)
            .clamp(4, 12)
            .min((week_region.width - day_count) / (day_count - 1))
    };
    let column_width = (week_region.width - column_gap * (day_count - 1)) / day_count;
    let date_font = percentage_pixels(week.date_size, canvas_height);
    let info_font = percentage_pixels(week.detail_size, canvas_height);
    let cell_y = week_region.y;
    let cell_height = week_region.height.max(1);
    // Square outlines on the background; today gets the accent outline
    // and a faint accent fill, later weeks a dimmer outline. The ordinary
    // outlines do not change from day to day, so they belong to the static
    // layer; today's outline is drawn over its cell with the rest.
    let border = frame_width(canvas_height);
    let plain = if is_current_week {
        (layout.panel, layout.background)
    } else {
        (
            mix(layout.background, layout.panel, 2, 3),
            layout.background,
        )
    };
    let today_frame = (layout.accent, mix(layout.background, layout.accent, 1, 8));
    let component = canvas.order.0;
    for column in 0..usize::from(week.day_count) {
        canvas.set_order((component, column + 1));
        let x = week_region.x + column as i32 * (column_width + column_gap);
        if pass.draws_static() {
            canvas.frame(
                x,
                cell_y,
                column_width,
                cell_height,
                border,
                plain.0,
                plain.1,
            );
        }
        if !pass.draws_dynamic() {
            continue;
        }
        let date = dates[week_index * 7 + usize::from(week.day_offset) + column];
        let day =
            calendar.and_then(|snapshot| snapshot.days.iter().find(|entry| entry.date == date));
        let is_today = date == today;
        let fill = if is_today {
            canvas.frame(
                x,
                cell_y,
                column_width,
                cell_height,
                border,
                today_frame.0,
                today_frame.1,
            );
            today_frame.1
        } else {
            plain.1
        };

        let text_x = x + padding;
        let text_width = (column_width - padding * 2).max(1);
        let mut text_y = cell_y + padding;
        let text_bottom = cell_y + cell_height - padding;
        let holiday = holidays.name(date);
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
                    ((u16::from(color[channel]) * 11 + u16::from(fill[channel]) * 9) / 20) as u8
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
        if let Some(name) = holiday.filter(|name| !name.is_empty()) {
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
            .filter(|value| week.show_weather && !value.trim().is_empty());
        let weather_font = percentage_pixels(week.weather_size, canvas_height);
        if let Some(weather) = weather {
            draw_weather_corner(
                canvas,
                text_x,
                text_width,
                text_bottom,
                weather_font,
                fade(layout.accent),
                weather,
                &layout.icons,
            )?;
        }
        let text_bottom = if week.show_weather {
            text_bottom - weather_corner_height(weather_font)
        } else {
            text_bottom
        };

        let room = lines_that_fit(text_y, text_bottom, info_font);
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
        match day {
            Some(entry) if !entry.events.is_empty() => {
                let (shown, hidden_count) =
                    split_events(entry.events.len(), usize::from(week.max_events), room);
                for event in entry.events.iter().take(shown) {
                    line(canvas, info_font, layout.text, event)?;
                }
                if hidden_count > 0 {
                    line(
                        canvas,
                        info_font,
                        layout.muted,
                        &fill_template(&week.more_text, &[("n", &hidden_count.to_string())])?,
                    )?;
                }
            }
            // An empty cell already says "nothing planned".
            _ => {}
        }
    }
    Ok(())
}

/// Lines of `font_height` that `draw_calendar_line` can still fit.
fn lines_that_fit(mut top: i32, bottom: i32, font_height: i32) -> usize {
    let mut count = 0;
    while top + font_height + 8 <= bottom {
        count += 1;
        top += font_height + 4;
    }
    count
}

/// How many events to show and how many the "ほか○件" line counts, given
/// the layout's limit and the lines the cell has room for. The last line
/// is kept for "ほか○件" whenever not every event fits.
fn split_events(total: usize, max_events: usize, room: usize) -> (usize, usize) {
    if total <= max_events.min(room) {
        (total, 0)
    } else {
        let shown = max_events.min(room.saturating_sub(1));
        (shown, total - shown)
    }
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
#[allow(clippy::too_many_arguments)]
fn draw_weather_corner(
    canvas: &mut Canvas,
    x: i32,
    width: i32,
    bottom: i32,
    font_height: i32,
    color: [u8; 3],
    weather: &str,
    icon_colors: &crate::layout::IconColors,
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
    canvas.touch(icon_x, top, icon_size, icon_size);
    weather_icon::draw(
        &mut canvas.pixels,
        canvas.width,
        canvas.height,
        icon_x,
        top,
        icon_size,
        icon,
        icon_colors,
    );
    // "12° / 7°" -> "12°/7°" in the bitmap digits the dates use, a size
    // smaller if it would not fit.
    let temperatures: String = weather
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest)
        .unwrap_or("")
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    let right = icon_x - icon_size / 4;
    // May reach a little into the cell padding, so "-2°/-5°" keeps its size
    // in the small cells.
    let room = right - (x - 4);
    // About 1.2 times the detail text: 3 in this week's cells, 2 below.
    let mut scale = ((font_height * 6 + 17) / 35).max(1);
    while scale > 1 && Canvas::text_width(&temperatures, scale) > room {
        scale -= 1;
    }
    let width = Canvas::text_width(&temperatures, scale);
    let digits_top = top + (icon_size - 7 * scale) / 2;
    canvas.text(right - width, digits_top, &temperatures, scale, color);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{lines_that_fit, split_events};

    #[test]
    fn events_fill_the_room_and_keep_a_line_for_the_rest() {
        // Everything fits.
        assert_eq!(split_events(3, 5, 7), (3, 0));
        // The layout limit is reached first.
        assert_eq!(split_events(5, 2, 7), (2, 3));
        // The cell runs out first: the last line says "ほか○件".
        assert_eq!(split_events(3, 5, 2), (1, 2));
        assert_eq!(split_events(2, 5, 2), (2, 0));
        assert_eq!(split_events(2, 5, 0), (0, 2));
    }

    #[test]
    fn line_count_matches_the_drawing_rule() {
        // Lines start at 43, 58, 73; the next would end past 92 - 8.
        assert_eq!(lines_that_fit(43, 92, 11), 3);
        assert_eq!(lines_that_fit(43, 50, 11), 0);
    }
}
