//! This PC at a glance: CPU, memory, fixed drives and uptime (as the layout
//! picks them), packed against
//! the left edge of the region. Each item is a big bitmap-digit value, a thin
//! gauge and a small label, like the device batteries next to it.

use super::canvas::{Canvas, TextAlign};
use crate::layout::{fill_template, Layout, PixelRegion, SystemItem, SystemLayout};
use crate::platform::system_stats::SystemStats;
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) fn draw_system(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    system_layout: &SystemLayout,
    font_size: i32,
    stats: &SystemStats,
) -> AppResult<()> {
    // Same vertical rhythm as the battery column: value, gauge, label.
    let value_height = font_size * 12 / 5;
    let gauge_height = (font_size / 5).max(3);
    let scale = (value_height * 3 / 5 / 7).max(1);
    let slot_width = 30 * scale;
    let gap = padding * 3;
    let stack_height = value_height + padding / 2 + gauge_height + padding / 2 + font_size;
    let top = region.y + (region.height - stack_height).max(0) / 2;

    let mut items: Vec<(String, Option<u8>, String)> = Vec::new();
    for item in &system_layout.items {
        match item {
            SystemItem::Cpu => items.push((
                format!("{}%", stats.cpu_percent),
                Some(stats.cpu_percent),
                system_layout.cpu_label.clone(),
            )),
            SystemItem::Memory => items.push((
                format!("{}%", stats.memory_percent),
                Some(stats.memory_percent),
                system_layout.memory_label.clone(),
            )),
            SystemItem::Disks => {
                let shown = |letter: char| {
                    system_layout
                        .drives
                        .as_ref()
                        .is_none_or(|drives| drives.contains(&letter))
                };
                for disk in stats.disks.iter().filter(|disk| shown(disk.letter)) {
                    items.push((
                        format_bytes(disk.free_bytes),
                        Some(disk.used_percent()),
                        fill_template(
                            &system_layout.disk_label,
                            &[("drive", &disk.letter.to_string())],
                        )?,
                    ));
                }
            }
            SystemItem::Uptime => items.push((
                format_uptime(stats.uptime_seconds),
                None,
                system_layout.uptime_label.clone(),
            )),
        }
    }
    for (index, (value, load, label)) in items.iter().enumerate() {
        let slot_x = region.x + index as i32 * (slot_width + gap);
        if slot_x + slot_width > region.x + region.width {
            break;
        }
        let value_width = value.chars().count() as i32 * 6 * scale - scale;
        canvas.text(
            slot_x + (slot_width - value_width) / 2,
            top + value_height - 7 * scale,
            value,
            scale,
            layout.text,
        );
        let gauge_y = top + value_height + padding / 2;
        if let Some(load) = load {
            canvas.rect(slot_x, gauge_y, slot_width, gauge_height, layout.panel);
            let filled = slot_width * i32::from((*load).min(100)) / 100;
            canvas.rect(
                slot_x,
                gauge_y,
                filled,
                gauge_height,
                load_color(*load, layout, system_layout),
            );
        }
        canvas.aligned_text(
            slot_x - gap / 2,
            gauge_y + gauge_height + padding / 2 - font_size / 8,
            slot_width + gap,
            font_size * 4 / 5,
            layout.muted,
            label,
            TextAlign::Center,
        )?;
    }
    Ok(())
}

/// Busy or full: the opposite of a battery, high is bad.
fn load_color(percent: u8, layout: &Layout, system: &SystemLayout) -> [u8; 3] {
    if percent >= system.critical_at {
        layout.critical
    } else if percent >= system.warning_at {
        layout.warning
    } else {
        layout.accent
    }
}

/// Free space in binary units, as Explorer shows it: "215G", "1.2T".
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

#[cfg(test)]
mod tests {
    use super::{format_bytes, format_uptime, load_color};
    use crate::layout::{compiled, Layout, NodeKind, SystemLayout};

    fn system_layout(layout: &Layout) -> SystemLayout {
        layout
            .resolve(1_920, 1_080)
            .unwrap()
            .iter()
            .find_map(|item| match item.kind {
                NodeKind::System(system) => Some(system.clone()),
                _ => None,
            })
            .expect("the bundled layout has a <system>")
    }
    use std::path::Path;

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
    fn load_colors_follow_the_layout_thresholds() {
        let (layout, _) =
            compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml")).unwrap();
        let system = SystemLayout {
            warning_at: 75,
            critical_at: 90,
            ..system_layout(&layout)
        };
        assert_eq!(load_color(95, &layout, &system), layout.critical);
        assert_eq!(load_color(90, &layout, &system), layout.critical);
        assert_eq!(load_color(75, &layout, &system), layout.warning);
        assert_eq!(load_color(74, &layout, &system), layout.accent);
    }
}
