//! Draws the dashboard: resolves the layout tree into regions and hands each
//! region to its component.

mod battery;
mod bmp;
mod canvas;
mod clock;
mod device_icon;
mod news;
mod vector;
pub mod weather_icon;
mod week;

use crate::calendar::{current_three_weeks, CalendarDate};
use crate::clock::LocalDateTime;
use crate::config::Config;
use crate::data::CalendarSnapshot;
use crate::layout::{Layout, NodeKind};
use canvas::{percentage_pixels, Canvas};
use std::error::Error;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub fn render_bmp(
    config: &Config,
    calendar: Option<&CalendarSnapshot>,
    clock: LocalDateTime,
    bluetooth_batteries: &[crate::platform::bluetooth_battery::BluetoothBattery],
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
            NodeKind::Battery(battery) => battery::draw_bluetooth_battery_header(
                &mut canvas,
                region,
                padding,
                layout,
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
            ),
            NodeKind::Week(week) => week::draw_week(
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
                news::draw_news(&mut canvas, region, padding, layout, news, calendar, height)?
            }
            NodeKind::Stack(_) | NodeKind::Spacer => {}
        }
    }

    bmp::write_bmp_atomic(&canvas, path)
}
