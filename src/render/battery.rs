//! Connected Bluetooth devices with a battery gauge each.

use super::canvas::Canvas;
use crate::layout::{Layout, PixelRegion};
use crate::platform::bluetooth_battery::BluetoothBattery;
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) fn draw_bluetooth_battery_header(
    canvas: &mut Canvas,
    header_region: PixelRegion,
    canvas_width: i32,
    padding: i32,
    layout: &Layout,
    font_size: i32,
    batteries: &[BluetoothBattery],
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
    batteries: &[BluetoothBattery],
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
mod tests {
    use super::{battery_fill_color, battery_header_lines};
    use crate::render::render_bmp;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use crate::clock::now_local;
    use crate::config::read_config;
    use crate::layout::compiled;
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
        let (layout, _) = compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml"))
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
