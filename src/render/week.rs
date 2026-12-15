//! One calendar week: seven day cells with date, holiday, weather and events.

use super::canvas::{draw_calendar_line, percentage_pixels, Canvas};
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
    let week_names = ["今週", "来週", "再来週"];
    let week_index = usize::from(week.offset);
    let is_current_week = week_index == 0;
    let row_height = week_region.height.max(1);
    let column_gap = (week_region.width / 240).clamp(4, 12);
    let column_width = ((week_region.width - column_gap * 6).max(7) / 7).max(1);
    let first_date = dates[week_index * 7];
    let last_date = dates[week_index * 7 + 6];
    let row_font = percentage_pixels(week.title_size, canvas_height);
    let date_font = percentage_pixels(week.date_size, canvas_height);
    let info_font = percentage_pixels(week.detail_size, canvas_height);
    let label_height = row_font + padding;
    let stale = is_current_week && calendar.is_some_and(|snapshot| snapshot.stale);
    let mut title = format!(
        "{}  {:02}/{:02}〜{:02}/{:02}",
        week_names[week_index], first_date.month, first_date.day, last_date.month, last_date.day
    );
    if stale {
        title.push_str("　・データが古い");
    }
    canvas.system_text(
        week_region.x,
        week_region.y,
        week_region.width,
        row_font,
        if stale { [240, 177, 70] } else { layout.accent },
        &title,
    )?;

    let cell_y = week_region.y + label_height;
    let cell_height = (row_height - label_height - padding / 2).max(1);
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
        canvas.rect(x, cell_y, column_width, cell_height, cell_color);
        canvas.rect(
            x,
            cell_y,
            column_width,
            if is_today { 3 } else { 1 },
            if is_today {
                layout.accent
            } else {
                layout.muted
            },
        );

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
        let day_label = format!(
            "{:02}/{:02}（{}）",
            date.month,
            date.day,
            date.weekday_label()
        );
        draw_calendar_line(
            canvas,
            text_x,
            &mut text_y,
            text_width,
            text_bottom,
            date_font,
            fade(day_color),
            &day_label,
        )?;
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

        // The week after next is too far out for a forecast: no weather row.
        let weather = day
            .and_then(|entry| entry.weather.as_deref())
            .filter(|value| week.offset < 2 && !value.trim().is_empty());
        if let Some(weather) = weather {
            draw_weather_line(
                canvas,
                text_x,
                &mut text_y,
                text_width,
                text_bottom,
                info_font,
                fade(layout.accent),
                weather,
            )?;
        }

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
            _ => line(canvas, info_font, layout.muted, "予定なし")?,
        }
    }
    Ok(())
}

/// Weather icon followed by the temperatures, e.g. [icon] 9° / 5°. The
/// condition word is left to the icon; unknown conditions keep their text.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_weather_line(
    canvas: &mut Canvas,
    x: i32,
    y: &mut i32,
    width: i32,
    bottom: i32,
    font_height: i32,
    color: [u8; 3],
    weather: &str,
) -> AppResult<()> {
    let Some(icon) = weather_icon::icon_for_weather(weather) else {
        return draw_calendar_line(canvas, x, y, width, bottom, font_height, color, weather);
    };
    let icon_size = (font_height * 2).max(14);
    if *y + icon_size + 4 > bottom {
        return Ok(());
    }
    weather_icon::draw(
        &mut canvas.pixels,
        canvas.width,
        canvas.height,
        x,
        *y,
        icon_size,
        icon,
    );
    let temperatures = weather
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest.trim())
        .unwrap_or("");
    let text_x = x + icon_size + icon_size / 4;
    canvas.system_text(
        text_x,
        *y + (icon_size - font_height) / 2,
        (width - (text_x - x)).max(1),
        font_height,
        color,
        temperatures,
    )?;
    *y += icon_size + 4;
    Ok(())
}
