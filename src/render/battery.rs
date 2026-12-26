//! Connected Bluetooth devices: one picture per device kind with its
//! battery level, packed against the right edge of the region (next to the
//! clock).

use super::canvas::Canvas;
use super::device_icon;
use crate::layout::{BatteryLayout, Layout, PixelRegion};
use crate::platform::bluetooth_battery::BluetoothBattery;
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) fn draw_bluetooth_battery_header(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    battery_layout: &BatteryLayout,
    font_size: i32,
    batteries: &[BluetoothBattery],
) -> AppResult<()> {
    let icon_size = font_size * 12 / 5;
    let gauge_height = (font_size / 5).max(3);
    let slot_width = font_size * 3;
    let gap = padding * 2;
    let stack_height = icon_size + padding / 2 + gauge_height + padding / 2 + font_size;
    let top = region.y + (region.height - stack_height).max(0) / 2;
    let shown = visible_count(batteries.len(), region.width, slot_width, gap);
    let shown = devices_to_show(batteries, shown);

    // Rightmost slot first, so the list grows leftward away from the clock.
    for (position, battery) in shown.into_iter().rev().enumerate() {
        let slot_x =
            region.x + region.width - (position as i32 + 1) * slot_width - position as i32 * gap;
        let level_color = battery_fill_color(battery.percent, layout, battery_layout);
        canvas.touch(
            slot_x + (slot_width - icon_size) / 2,
            top,
            icon_size,
            icon_size,
        );
        device_icon::draw(
            &mut canvas.pixels,
            canvas.width,
            canvas.height,
            slot_x + (slot_width - icon_size) / 2,
            top,
            icon_size,
            battery.kind,
            layout.text,
            layout.background,
        );

        let gauge_y = top + icon_size + padding / 2;
        let gauge_x = slot_x + (slot_width - icon_size) / 2;
        canvas.rect(gauge_x, gauge_y, icon_size, gauge_height, layout.panel);
        let filled = icon_size * i32::from(battery.percent.min(100)) / 100;
        canvas.rect(gauge_x, gauge_y, filled, gauge_height, level_color);

        // Percentage in the clock's bitmap digits, centered under the icon.
        let label = format!("{}%", battery.percent);
        let scale = (font_size * 2 / 3 / 7).max(1);
        let label_width = label.chars().count() as i32 * 6 * scale - scale;
        canvas.text(
            slot_x + (slot_width - label_width) / 2,
            gauge_y + gauge_height + padding / 2 + (font_size - 7 * scale) / 2,
            &label,
            scale,
            if battery.percent <= battery_layout.warning_at {
                level_color
            } else {
                layout.text
            },
        );
    }
    Ok(())
}

/// The `slots` devices to draw, in their usual order. When not all fit,
/// the ones with the least charge are kept: those are the ones to act on.
fn devices_to_show(batteries: &[BluetoothBattery], slots: usize) -> Vec<&BluetoothBattery> {
    let mut by_charge: Vec<usize> = (0..batteries.len()).collect();
    by_charge.sort_by_key(|&index| (batteries[index].percent, index));
    let mut kept: Vec<usize> = by_charge.into_iter().take(slots).collect();
    kept.sort_unstable();
    kept.into_iter().map(|index| &batteries[index]).collect()
}

/// How many device slots fit in `width`.
fn visible_count(devices: usize, width: i32, slot_width: i32, gap: i32) -> usize {
    if slot_width <= 0 || width < slot_width {
        return 0;
    }
    devices.min(((width + gap) / (slot_width + gap)) as usize)
}

fn battery_fill_color(percent: u8, layout: &Layout, battery: &BatteryLayout) -> [u8; 3] {
    if percent <= battery.critical_at {
        layout.critical
    } else if percent <= battery.warning_at {
        layout.warning
    } else {
        layout.accent
    }
}

#[cfg(test)]
mod tests {
    use super::{battery_fill_color, devices_to_show, visible_count};
    use crate::clock::now_local;
    use crate::config::read_config;
    use crate::devices::DeviceKind;
    use crate::layout::compiled;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use crate::render::{render_image, RenderInput};
    use std::env;
    use std::path::{Path, PathBuf};

    fn fixture_batteries() -> Vec<BluetoothBattery> {
        vec![
            BluetoothBattery {
                name: "ヘッドホン".to_owned(),
                percent: 86,
                kind: DeviceKind::Headphones,
            },
            BluetoothBattery {
                name: "キーボード".to_owned(),
                percent: 72,
                kind: DeviceKind::Keyboard,
            },
            BluetoothBattery {
                name: "マウス".to_owned(),
                percent: 15,
                kind: DeviceKind::Mouse,
            },
            BluetoothBattery {
                name: "コントローラー".to_owned(),
                percent: 100,
                kind: DeviceKind::Gamepad,
            },
            BluetoothBattery {
                name: "その他".to_owned(),
                percent: 55,
                kind: DeviceKind::Other,
            },
        ]
    }

    #[test]
    fn the_lowest_batteries_stay_when_slots_run_out() {
        let batteries = fixture_batteries();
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
    }

    #[test]
    fn only_whole_slots_are_shown() {
        assert_eq!(visible_count(5, 300, 60, 20), 4);
        assert_eq!(visible_count(5, 299, 60, 20), 3);
        assert_eq!(visible_count(2, 300, 60, 20), 2);
        assert_eq!(visible_count(2, 50, 60, 20), 0);
    }

    #[test]
    fn battery_icon_color_tracks_low_medium_and_healthy_levels() {
        let (layout, _) =
            compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml")).unwrap();
        let battery = crate::layout::BatteryLayout {
            font_size: 200,
            warning_at: 50,
            critical_at: 20,
        };
        assert_eq!(battery_fill_color(20, &layout, &battery), layout.critical);
        assert_eq!(battery_fill_color(21, &layout, &battery), layout.warning);
        assert_eq!(battery_fill_color(50, &layout, &battery), layout.warning);
        assert_eq!(battery_fill_color(51, &layout, &battery), layout.accent);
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
        let batteries = fixture_batteries();
        let stats = crate::platform::system_stats::read_system_stats();
        let input = RenderInput {
            config: &config,
            calendar: None,
            clock: now_local(),
            bluetooth_batteries: &batteries,
            system_stats: &stats,
            layout: &layout,
        };
        render_image(&input, None, &output_path).expect("render battery preview");
    }
}
