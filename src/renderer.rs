use crate::calendar::{current_three_weeks, CalendarDate};
use crate::clock::LocalDateTime;
use crate::config::Config;
use crate::data::{CalendarSnapshot, DataItem, DataSnapshot, ItemState};
use crate::layout::{ClockLayout, Layout, NewsLayout, NodeKind, PixelRegion, WeekLayout};
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

type AppResult<T> = Result<T, Box<dyn Error>>;

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32, color: [u8; 3]) -> Self {
        let mut pixels = vec![0; width as usize * height as usize * 3];
        for pixel in pixels.chunks_exact_mut(3) {
            pixel.copy_from_slice(&color);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: [u8; 3]) {
        let x0 = x.max(0).min(self.width as i32);
        let y0 = y.max(0).min(self.height as i32);
        let x1 = x.saturating_add(width).max(0).min(self.width as i32);
        let y1 = y.saturating_add(height).max(0).min(self.height as i32);
        for row in y0..y1 {
            for column in x0..x1 {
                let offset = (row as usize * self.width as usize + column as usize) * 3;
                self.pixels[offset..offset + 3].copy_from_slice(&color);
            }
        }
    }

    fn text(&mut self, x: i32, y: i32, value: &str, scale: i32, color: [u8; 3]) {
        let mut cursor = x;
        for character in value.chars() {
            let rows = glyph(character);
            for (row_index, bits) in rows.iter().enumerate() {
                for column in 0..5 {
                    if bits & (1 << (4 - column)) != 0 {
                        self.rect(
                            cursor + column * scale,
                            y + row_index as i32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
            cursor += 6 * scale;
            if cursor >= self.width as i32 {
                break;
            }
        }
    }

    fn system_text(
        &mut self,
        x: i32,
        y: i32,
        max_width: i32,
        font_height: i32,
        color: [u8; 3],
        value: &str,
    ) -> AppResult<()> {
        crate::system_font::draw_text(
            &mut self.pixels,
            self.width,
            self.height,
            x,
            y,
            max_width,
            font_height,
            color,
            value,
        )
    }
}

pub fn render_bmp(
    config: &Config,
    data: Option<&DataSnapshot>,
    clock: LocalDateTime,
    bluetooth_batteries: &[crate::bluetooth_battery::BluetoothBattery],
    layout: &Layout,
    path: &Path,
) -> AppResult<()> {
    match data {
        Some(snapshot) => match snapshot.calendar.as_ref() {
            Some(calendar) => render_calendar_bmp(
                config,
                Some(calendar),
                clock,
                bluetooth_batteries,
                layout,
                path,
            ),
            None => render_legacy_bmp(config, Some(&snapshot.items), clock, path),
        },
        None => render_calendar_bmp(config, None, clock, bluetooth_batteries, layout, path),
    }
}

fn render_legacy_bmp(
    config: &Config,
    items: Option<&[DataItem]>,
    clock: LocalDateTime,
    path: &Path,
) -> AppResult<()> {
    let mut canvas = Canvas::new(config.width, config.height, [17, 24, 39]);
    let w = config.width as i32;
    let h = config.height as i32;
    let margin = (w / 18).max(28);
    let panel = [29, 40, 57];
    let dim = [155, 170, 190];
    let bright = [240, 245, 250];
    let small = (w / 800).clamp(1, 3);
    let large = (w / 480).clamp(2, 6);

    canvas.rect(0, 0, w, (h / 180).max(5), config.accent);
    canvas.rect(
        margin,
        margin,
        (w - margin * 2).max(1),
        (h / 4).max(120),
        panel,
    );
    canvas.rect(
        margin,
        margin,
        (w / 130).max(6),
        (h / 4).max(120),
        config.accent,
    );
    canvas.text(margin * 2, margin * 2, &config.title, large, bright);
    canvas.text(
        margin * 2,
        margin * 2 + 10 * large,
        &config.subtitle,
        small,
        dim,
    );

    let date = clock.date_label();
    let time = clock.time_label();
    let clock_scale = (h / 100).clamp(3, 16);
    let date_scale = (clock_scale / 4).max(1);
    let clock_right = w - margin * 2;
    let date_x = (clock_right - date.chars().count() as i32 * 6 * date_scale).max(margin * 2);
    let time_x = (clock_right - time.chars().count() as i32 * 6 * clock_scale).max(margin * 2);
    let date_y = margin * 2;
    canvas.text(date_x, date_y, &date, date_scale, dim);
    canvas.text(time_x, date_y + 9 * date_scale, &time, clock_scale, bright);

    let card_y = margin + (h / 3).max(150);
    let card_height = (h / 3).max(150);
    canvas.rect(margin, card_y, (w - margin * 2).max(1), card_height, panel);
    let visible_items = items.filter(|items| !items.is_empty());
    if let Some(items) = visible_items {
        canvas.text(margin * 2, card_y + margin, "LIVE DATA", small, dim);
        let first_row_y = card_y + margin + 14 * small;
        let row_step = 26 * small;
        let bottom = card_y + card_height - margin / 2;
        let row_count = ((bottom - first_row_y).max(0) / row_step).max(0) as usize;
        let visible_count = items.len().min(row_count);
        for (index, item) in items.iter().take(visible_count).enumerate() {
            draw_item(
                &mut canvas,
                item,
                margin * 2,
                first_row_y + index as i32 * row_step,
                w,
                small,
                dim,
                bright,
            );
        }
        if items.len() > visible_count {
            canvas.text(
                margin,
                h - margin * 2,
                &format!(
                    "{} MORE ITEMS - EDIT DASHBOARD.INI",
                    items.len() - visible_count
                ),
                small,
                dim,
            );
        } else {
            canvas.text(
                margin,
                h - margin * 2,
                "EDIT DASHBOARD.INI TO CHANGE THIS WALLPAPER",
                small,
                dim,
            );
        }
    } else {
        canvas.text(margin * 2, card_y + margin, "CURRENT STATUS", small, dim);
        canvas.rect(
            margin * 2,
            card_y + margin + 14 * small,
            8 * small,
            8 * small,
            config.accent,
        );
        canvas.text(
            margin * 2 + 16 * small,
            card_y + margin + 14 * small,
            &config.status,
            small,
            bright,
        );
        canvas.text(
            margin,
            h - margin * 2,
            "EDIT DASHBOARD.INI TO CHANGE THIS WALLPAPER",
            small,
            dim,
        );
    }

    write_bmp_atomic(&canvas, path)
}

fn render_calendar_bmp(
    config: &Config,
    calendar: Option<&CalendarSnapshot>,
    clock: LocalDateTime,
    bluetooth_batteries: &[crate::bluetooth_battery::BluetoothBattery],
    layout: &Layout,
    path: &Path,
) -> AppResult<()> {
    let mut canvas = Canvas::new(config.width, config.height, layout.background);
    let width = config.width as i32;
    let height = config.height as i32;
    let placed = layout.resolve(config.width, config.height)?;
    let padding = (height / 100).clamp(4, 10);
    let today = CalendarDate {
        year: clock.year,
        month: clock.month as u8,
        day: clock.day as u8,
    };
    let dates = current_three_weeks(today);

    canvas.rect(0, 0, width, (height / 180).max(4), layout.accent);
    for item in &placed {
        let region = item.region;
        match item.kind {
            NodeKind::Battery(battery) => draw_bluetooth_battery_header(
                &mut canvas,
                region,
                width,
                padding,
                layout,
                percentage_pixels(battery.font_size, height),
                bluetooth_batteries,
            )?,
            NodeKind::Clock(clock_layout) => {
                draw_clock(&mut canvas, region, padding, layout, clock_layout, clock, height)
            }
            NodeKind::Week(week) => draw_week(
                &mut canvas,
                region,
                padding,
                layout,
                week,
                &dates,
                today,
                calendar,
                height,
            )?,
            NodeKind::News(news) => {
                draw_news(&mut canvas, region, padding, layout, news, calendar, height)?
            }
            NodeKind::Stack(_) | NodeKind::Spacer => {}
        }
    }

    write_bmp_atomic(&canvas, path)
}

fn draw_clock(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    clock_layout: &ClockLayout,
    clock: LocalDateTime,
    canvas_height: i32,
) {
    let clock_scale = (percentage_pixels(clock_layout.time_size, canvas_height) / 7).max(1);
    let date_scale = (percentage_pixels(clock_layout.date_size, canvas_height) / 7).max(1);
    let clock_y = region.y + padding;
    let clock_left = region.x + padding;
    let clock_right = region.x + region.width - padding;
    let date = clock.date_label();
    let time = clock.time_label();
    let date_x = (clock_right - date.chars().count() as i32 * 6 * date_scale).max(clock_left);
    let time_x = (clock_right - time.chars().count() as i32 * 6 * clock_scale).max(clock_left);
    canvas.text(date_x, clock_y, &date, date_scale, layout.muted);
    canvas.text(
        time_x,
        clock_y + 9 * date_scale,
        &time,
        clock_scale,
        layout.text,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_week(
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
        week_names[week_index],
        first_date.month,
        first_date.day,
        last_date.month,
        last_date.day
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
        let day = calendar.and_then(|snapshot| snapshot.days.iter().find(|entry| entry.date == date));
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
            if is_today { layout.accent } else { layout.muted },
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
                    ((u16::from(color[channel]) * 11 + u16::from(cell_color[channel]) * 9) / 20) as u8
                })
            } else {
                color
            }
        };
        let day_label = format!("{:02}/{:02}（{}）", date.month, date.day, date.weekday_label());
        draw_calendar_line(
            canvas, text_x, &mut text_y, text_width, text_bottom, date_font, fade(day_color), &day_label,
        )?;
        if let Some(name) = holiday {
            draw_calendar_line(
                canvas, text_x, &mut text_y, text_width, text_bottom, info_font, fade(layout.holiday), name,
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
            draw_calendar_line(canvas, text_x, &mut text_y, text_width, text_bottom, font, color, text)
        };
        let max_events = usize::from(week.max_events);
        match day {
            Some(entry) if !entry.events.is_empty() => {
                for event in entry.events.iter().take(max_events) {
                    line(canvas, info_font, layout.text, event)?;
                }
                let hidden_count = entry.events.len().saturating_sub(max_events);
                if hidden_count > 0 {
                    line(canvas, info_font, layout.muted, &format!("ほか{hidden_count}件"))?;
                }
            }
            _ => line(canvas, info_font, layout.muted, "予定なし")?,
        }
    }
    Ok(())
}

fn draw_news(
    canvas: &mut Canvas,
    news_region: PixelRegion,
    padding: i32,
    layout: &Layout,
    news: &NewsLayout,
    calendar: Option<&CalendarSnapshot>,
    canvas_height: i32,
) -> AppResult<()> {
    canvas.rect(
        news_region.x,
        news_region.y,
        news_region.width,
        news_region.height,
        layout.panel,
    );
    canvas.rect(
        news_region.x,
        news_region.y,
        news_region.width,
        (canvas_height / 540).max(2),
        layout.accent,
    );
    let news_font = percentage_pixels(news.font_size, canvas_height);
    let weather_attribution = calendar.and_then(|snapshot| snapshot.weather_attribution.as_deref());
    let attribution_font = (news_font * 2 / 3).max(8);
    let attribution_height = if weather_attribution.is_some() {
        attribution_font + padding / 2
    } else {
        0
    };
    let news_content_bottom = news_region.y + news_region.height - padding - attribution_height;
    let news_x = news_region.x + padding;
    let news_width = (news_region.width - padding * 2).max(1);
    let mut news_text_y = news_region.y + padding;
    canvas.system_text(
        news_x,
        news_text_y,
        news_width,
        news_font,
        layout.accent,
        &news.title,
    )?;
    news_text_y += news_font + padding;
    let headlines = calendar
        .map(|snapshot| snapshot.news.as_slice())
        .unwrap_or(&[]);
    if headlines.is_empty() {
        if news_text_y + news_font + 8 <= news_content_bottom {
            canvas.system_text(
                news_x,
                news_text_y,
                news_width,
                news_font,
                layout.muted,
                "ニュースなし",
            )?;
        }
    } else {
        let row_height = news_font + padding / 2;
        let rows = news_rows_that_fit(news_content_bottom - news_text_y, news_font, row_height);
        let columns = i32::from(news.columns.max(1));
        let column_gap = padding * 3;
        let column_width = ((news_width - column_gap * (columns - 1)) / columns).max(1);
        let capacity = rows * columns as usize;
        for (index, headline) in headlines.iter().take(news.max_items.min(capacity)).enumerate() {
            let column = (index / rows.max(1)) as i32;
            let row = (index % rows.max(1)) as i32;
            canvas.system_text(
                news_x + column * (column_width + column_gap),
                news_text_y + row * row_height,
                column_width,
                news_font,
                layout.text,
                headline,
            )?;
        }
    }
    if let Some(attribution) = weather_attribution {
        let attribution_y = news_region.y + news_region.height - padding - attribution_font;
        canvas.system_text(
            news_x,
            attribution_y,
            news_width,
            attribution_font,
            layout.muted,
            attribution,
        )?;
    }
    Ok(())
}

fn draw_bluetooth_battery_header(
    canvas: &mut Canvas,
    header_region: PixelRegion,
    canvas_width: i32,
    padding: i32,
    layout: &Layout,
    font_size: i32,
    batteries: &[crate::bluetooth_battery::BluetoothBattery],
) -> AppResult<()> {
    if batteries.is_empty() {
        return Ok(());
    }

    canvas.rect(
        header_region.x,
        header_region.y,
        header_region.width,
        header_region.height,
        layout.panel,
    );
    canvas.rect(
        header_region.x,
        header_region.y,
        (canvas_width / 180).max(5),
        header_region.height,
        layout.accent,
    );

    let text_boundary = (header_region.width - padding * 2).max(1);
    let row_height = (font_size + padding / 2).max(1);
    let rows_that_fit = ((header_region.height - padding * 2).max(1) / row_height).max(1) as usize;
    let visible_rows = battery_header_lines(batteries, rows_that_fit);
    let device_rows = if batteries.len() <= rows_that_fit {
        batteries.len()
    } else if rows_that_fit == 1 {
        1
    } else {
        rows_that_fit - 1
    };
    let icon_width = (font_size * 4 / 5).max(14);
    let text_x = header_region.x + padding + icon_width + padding / 2;
    let text_width = (text_boundary - icon_width - padding / 2).max(1);
    for (index, line) in visible_rows.iter().enumerate() {
        let row_y = header_region.y + padding + index as i32 * row_height;
        if index < device_rows {
            draw_battery_icon(
                canvas,
                header_region.x + padding,
                row_y + (font_size - (font_size * 2 / 5).max(8)) / 2,
                font_size,
                batteries[index].percent,
                layout.accent,
                layout.muted,
                layout.panel,
            );
        }
        canvas.system_text(text_x, row_y, text_width, font_size, layout.text, line)?;
    }
    Ok(())
}

fn draw_battery_icon(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    font_size: i32,
    percent: u8,
    healthy_color: [u8; 3],
    border_color: [u8; 3],
    empty_color: [u8; 3],
) {
    let height = (font_size * 2 / 5).max(8);
    let total_width = (font_size * 4 / 5).max(14);
    let terminal_width = (height / 5).max(2);
    let body_width = (total_width - terminal_width).max(8);
    let inner_width = (body_width - 2).max(1);
    let inner_height = (height - 2).max(1);
    let x_inner = x + 1;
    let y_inner = y + 1;

    canvas.rect(x, y, body_width, height, border_color);
    canvas.rect(x_inner, y_inner, inner_width, inner_height, empty_color);
    let fill_width = inner_width * i32::from(percent.min(100)) / 100;
    if fill_width > 0 {
        canvas.rect(
            x_inner,
            y_inner,
            fill_width,
            inner_height,
            battery_fill_color(percent, healthy_color),
        );
    }
    canvas.rect(
        x + body_width,
        y + height / 3,
        terminal_width,
        (height / 3).max(2),
        border_color,
    );
}

fn battery_fill_color(percent: u8, healthy_color: [u8; 3]) -> [u8; 3] {
    match percent {
        0..=20 => [232, 91, 91],
        21..=50 => [240, 177, 70],
        _ => healthy_color,
    }
}

fn battery_header_lines(
    batteries: &[crate::bluetooth_battery::BluetoothBattery],
    rows_that_fit: usize,
) -> Vec<String> {
    if batteries.is_empty() || rows_that_fit == 0 {
        return Vec::new();
    }

    if batteries.len() <= rows_that_fit {
        return batteries
            .iter()
            .map(|battery| format!("{}  {}%", battery.name, battery.percent))
            .collect();
    }

    if rows_that_fit == 1 {
        let first = &batteries[0];
        return vec![format!(
            "{}  {}% ほか{}台",
            first.name,
            first.percent,
            batteries.len() - 1
        )];
    }

    let mut lines: Vec<String> = batteries
        .iter()
        .take(rows_that_fit - 1)
        .map(|battery| format!("{}  {}%", battery.name, battery.percent))
        .collect();
    lines.push(format!("ほか{}台", batteries.len() - (rows_that_fit - 1)));
    lines
}

#[cfg(test)]
mod bluetooth_battery_tests {
    use super::{battery_fill_color, battery_header_lines, render_bmp};
    use crate::bluetooth_battery::BluetoothBattery;
    use crate::clock::now_local;
    use crate::config::read_config;
    use crate::layout_ir;
    use std::env;
    use std::path::{Path, PathBuf};

    fn fixture_batteries() -> Vec<BluetoothBattery> {
        vec![
            BluetoothBattery {
                name: "ヘッドホン".to_owned(),
                percent: 86,
            },
            BluetoothBattery {
                name: "キーボード".to_owned(),
                percent: 72,
            },
        ]
    }

    #[test]
    fn header_shows_each_connected_device_and_percentage() {
        assert_eq!(
            battery_header_lines(&fixture_batteries(), 2),
            vec!["ヘッドホン  86%", "キーボード  72%"]
        );
    }

    #[test]
    fn header_summarizes_devices_that_do_not_fit() {
        assert_eq!(
            battery_header_lines(&fixture_batteries(), 1),
            vec!["ヘッドホン  86% ほか1台"]
        );
    }

    #[test]
    fn header_is_empty_when_windows_has_no_battery_reports() {
        assert!(battery_header_lines(&[], 4).is_empty());
    }

    #[test]
    fn battery_icon_color_tracks_low_medium_and_healthy_levels() {
        let accent = [85, 194, 163];
        assert_eq!(battery_fill_color(20, accent), [232, 91, 91]);
        assert_eq!(battery_fill_color(21, accent), [240, 177, 70]);
        assert_eq!(battery_fill_color(50, accent), [240, 177, 70]);
        assert_eq!(battery_fill_color(51, accent), accent);
    }

    #[test]
    fn optional_preview_uses_sample_headphones_and_keyboard() {
        let Ok(output_path) = env::var("WALLPAPER_DASHBOARD_BATTERY_PREVIEW") else {
            return;
        };
        let output_path = PathBuf::from(output_path);
        let config = read_config(Path::new("dashboard.ini")).expect("read dashboard config");
        let (layout, _) = layout_ir::read_file(Path::new("layouts/calendar-dashboard.compiled.xml"))
            .expect("read compiled layout");
        render_bmp(
            &config,
            None,
            now_local(),
            &fixture_batteries(),
            &layout,
            &output_path,
        )
        .expect("render battery preview");
    }
}

/// Headline rows that fit in `height`, keeping the 8 px bottom margin the
/// other text lines use.
fn news_rows_that_fit(height: i32, font: i32, row_height: i32) -> usize {
    if height < font + 8 || row_height < 1 {
        return 0;
    }
    ((height - font - 8) / row_height + 1) as usize
}

/// Weather icon followed by the temperatures, e.g. [icon] 9° / 5°. The
/// condition word is left to the icon; unknown conditions keep their text.
#[allow(clippy::too_many_arguments)]
fn draw_weather_line(
    canvas: &mut Canvas,
    x: i32,
    y: &mut i32,
    width: i32,
    bottom: i32,
    font_height: i32,
    color: [u8; 3],
    weather: &str,
) -> AppResult<()> {
    let Some(icon) = crate::weather_icon::icon_for_weather(weather) else {
        return draw_calendar_line(canvas, x, y, width, bottom, font_height, color, weather);
    };
    let icon_size = (font_height * 2).max(14);
    if *y + icon_size + 4 > bottom {
        return Ok(());
    }
    crate::weather_icon::draw(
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

fn percentage_pixels(value: u32, canvas_height: i32) -> i32 {
    ((u64::from(value) * canvas_height as u64 + 5_000) / 10_000).max(1) as i32
}

fn draw_calendar_line(
    canvas: &mut Canvas,
    x: i32,
    y: &mut i32,
    width: i32,
    bottom: i32,
    font_height: i32,
    color: [u8; 3],
    text: &str,
) -> AppResult<()> {
    if *y + font_height + 8 <= bottom {
        canvas.system_text(x, *y, width, font_height, color, text)?;
        *y += font_height + 4;
    }
    Ok(())
}

fn draw_item(
    canvas: &mut Canvas,
    item: &DataItem,
    x: i32,
    y: i32,
    canvas_width: i32,
    scale: i32,
    dim: [u8; 3],
    bright: [u8; 3],
) {
    let state = if item.stale {
        "STALE"
    } else {
        item.state.as_str()
    };
    let color = if item.stale {
        [240, 177, 70]
    } else {
        state_color(item.state)
    };
    let maximum_chars = ((canvas_width - x * 2).max(1) / (6 * scale)).max(1) as usize;
    canvas.text(x, y, &display_text(&item.label, maximum_chars), scale, dim);
    let state_width = state.chars().count() as i32 * 6 * scale;
    canvas.text(
        (canvas_width - x - state_width).max(x),
        y,
        state,
        scale,
        color,
    );

    let value = item.value.as_deref().unwrap_or(match item.state {
        ItemState::Error => "ERROR",
        _ => "NO DATA",
    });
    canvas.text(
        x,
        y + 8 * scale,
        &display_text(value, maximum_chars),
        scale,
        bright,
    );
    if let Some(detail) = &item.detail {
        canvas.text(
            x,
            y + 16 * scale,
            &display_text(detail, maximum_chars),
            scale,
            dim,
        );
    }
}

fn display_text(value: &str, maximum_chars: usize) -> String {
    value
        .chars()
        .take(maximum_chars)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn state_color(state: ItemState) -> [u8; 3] {
    match state {
        ItemState::Ok => [85, 194, 163],
        ItemState::Warning => [240, 177, 70],
        ItemState::Error => [235, 91, 91],
        ItemState::Unknown => [155, 170, 190],
    }
}

fn write_bmp_atomic(canvas: &Canvas, path: &Path) -> AppResult<()> {
    let row_size = (canvas.width as usize * 3 + 3) & !3;
    let image_size = row_size
        .checked_mul(canvas.height as usize)
        .ok_or("image size overflow")?;
    let file_size = 54usize
        .checked_add(image_size)
        .ok_or("file size overflow")?;
    if file_size > u32::MAX as usize {
        return Err("BMP exceeds the format's 4 GiB limit".into());
    }

    let temp_path = PathBuf::from(format!("{}.tmp", path.display()));
    let file = File::create(&temp_path)
        .map_err(|error| format!("cannot create {}: {error}", temp_path.display()))?;
    let mut writer = BufWriter::new(file);
    writer.write_all(b"BM")?;
    write_u32(&mut writer, file_size as u32)?;
    write_u16(&mut writer, 0)?;
    write_u16(&mut writer, 0)?;
    write_u32(&mut writer, 54)?;
    write_u32(&mut writer, 40)?;
    write_i32(&mut writer, canvas.width as i32)?;
    write_i32(&mut writer, canvas.height as i32)?;
    write_u16(&mut writer, 1)?;
    write_u16(&mut writer, 24)?;
    write_u32(&mut writer, 0)?;
    write_u32(&mut writer, image_size as u32)?;
    write_i32(&mut writer, 2835)?;
    write_i32(&mut writer, 2835)?;
    write_u32(&mut writer, 0)?;
    write_u32(&mut writer, 0)?;

    let padding = vec![0; row_size - canvas.width as usize * 3];
    for y in (0..canvas.height as usize).rev() {
        let start = y * canvas.width as usize * 3;
        for pixel in canvas.pixels[start..start + canvas.width as usize * 3].chunks_exact(3) {
            writer.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
        writer.write_all(&padding)?;
    }
    writer.flush()?;
    drop(writer);
    fs::rename(&temp_path, path)
        .map_err(|error| format!("cannot finalize {}: {error}", path.display()))?;
    Ok(())
}

fn write_u16(writer: &mut impl Write, value: u16) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn write_u32(writer: &mut impl Write, value: u32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn write_i32(writer: &mut impl Write, value: i32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn glyph(character: char) -> [u8; 7] {
    match character.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        '.' => [0, 0, 0, 0, 0, 6, 6],
        ',' => [0, 0, 0, 0, 4, 4, 8],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '#' => [10, 31, 10, 10, 31, 10, 0],
        '%' => [17, 2, 4, 8, 16, 17, 0],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
