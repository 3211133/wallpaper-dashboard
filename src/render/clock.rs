use super::canvas::{percentage_pixels, Canvas, TextAlign, TextStyle};
use crate::clock::LocalDateTime;
use crate::layout::{ClockLayout, ClockStyle, Layout, PixelRegion};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const THIN: TextStyle = TextStyle {
    face: "Segoe UI Light",
    weight: 300,
    align: TextAlign::Right,
};

pub(super) fn draw_clock(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    clock_layout: &ClockLayout,
    clock: LocalDateTime,
    canvas_height: i32,
) -> AppResult<()> {
    if clock_layout.style == ClockStyle::Thin {
        return draw_thin_clock(
            canvas,
            region,
            padding,
            layout,
            clock_layout,
            clock,
            canvas_height,
        );
    }
    let clock_scale = (percentage_pixels(clock_layout.time_size, canvas_height) / 7).max(1);
    let date_scale = (percentage_pixels(clock_layout.date_size, canvas_height) / 7).max(1);
    let clock_y = region.y + padding;
    let clock_left = region.x + padding;
    let clock_right = region.x + region.width - padding;
    let date = clock.format_date(&clock_layout.date_format)?;
    let time = clock.format_time(&clock_layout.time_format)?;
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
    Ok(())
}

/// Date above a large thin time, both right-aligned. Font sizes are em
/// heights, so they are scaled up to give digits the requested height.
fn draw_thin_clock(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    clock_layout: &ClockLayout,
    clock: LocalDateTime,
    canvas_height: i32,
) -> AppResult<()> {
    let date_font = percentage_pixels(clock_layout.date_size, canvas_height) * 4 / 3;
    let time_font = percentage_pixels(clock_layout.time_size, canvas_height) * 7 / 5;
    let x = region.x + padding;
    let width = (region.width - padding * 2).max(1);
    let date = clock.format_date(&clock_layout.date_format)?;
    canvas.styled_text(
        x,
        region.y + padding,
        width,
        date_font,
        layout.muted,
        &date,
        TextStyle {
            face: "Yu Gothic UI",
            ..THIN
        },
    )?;
    canvas.styled_text(
        x,
        // The em box has room above the digits; pull the time up into it.
        region.y + padding + date_font * 3 / 4 - time_font / 6,
        width,
        time_font,
        layout.text,
        &clock.format_time(&clock_layout.time_format)?,
        THIN,
    )
}
