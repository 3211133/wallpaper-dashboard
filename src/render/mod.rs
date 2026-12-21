//! Draws the dashboard: resolves the layout tree into regions and hands each
//! region to its component.

mod battery;
mod canvas;
mod clock;
mod device_icon;
mod news;
mod output;
mod sky;
mod system;
mod vector;
pub mod weather_icon;
mod week;

use crate::calendar::{three_weeks, CalendarDate};
use crate::clock::LocalDateTime;
use crate::config::Config;
use crate::data::CalendarSnapshot;
use crate::layout::{Layout, NodeKind};
use canvas::{percentage_pixels, Canvas};
use std::error::Error;
use std::path::Path;

pub(crate) use canvas::has_pixel_glyph;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub fn render_bmp(
    config: &Config,
    calendar: Option<&CalendarSnapshot>,
    clock: LocalDateTime,
    bluetooth_batteries: &[crate::platform::bluetooth_battery::BluetoothBattery],
    system_stats: &crate::platform::system_stats::SystemStats,
    layout: &Layout,
    path: &Path,
) -> AppResult<()> {
    let mut canvas = Canvas::new(config.width, config.height, layout.background);
    // Text styles take a 'static face; one render per process, so the
    // small leak is fine.
    canvas.text_face = Box::leak(layout.font.clone().into_boxed_str());
    let height = config.height as i32;
    let placed = layout.resolve(config.width, config.height)?;
    let padding = match layout.inner_padding {
        Some(padding) => percentage_pixels(padding, height),
        None => (height / 100).clamp(4, 10),
    };
    let today = CalendarDate {
        year: clock.year,
        month: clock.month as u8,
        day: clock.day as u8,
    };
    let dates = three_weeks(today, layout.week_start);

    for item in &placed {
        let region = item.region;
        match item.kind {
            NodeKind::Battery(battery) => battery::draw_bluetooth_battery_header(
                &mut canvas,
                region,
                padding,
                layout,
                battery,
                percentage_pixels(battery.font_size, height),
                bluetooth_batteries,
            )?,
            NodeKind::Clock(clock_layout) => clock::draw_clock(
                &mut canvas,
                region,
                padding,
                layout,
                clock_layout,
                clock,
                height,
            )?,
            NodeKind::Week(week) => week::draw_week(
                &mut canvas,
                region,
                padding,
                layout,
                week,
                &dates,
                today,
                calendar,
                &config.holidays,
                height,
            )?,
            NodeKind::News(news) => {
                news::draw_news(&mut canvas, region, padding, layout, news, calendar, height)?
            }
            NodeKind::Sky(sky_layout) => sky::draw_sky(
                &mut canvas,
                region,
                padding,
                layout,
                sky_layout,
                calendar,
                clock,
                height,
            )?,
            NodeKind::System(system_layout) => system::draw_system(
                &mut canvas,
                region,
                padding,
                layout,
                system_layout,
                percentage_pixels(system_layout.font_size, height),
                system_stats,
            )?,
            NodeKind::Stack(_) | NodeKind::Spacer => {}
        }
    }

    output::write_image_atomic(&canvas, path)
}
