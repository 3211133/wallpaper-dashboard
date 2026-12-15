use super::canvas::{percentage_pixels, Canvas};
use crate::clock::LocalDateTime;
use crate::layout::{ClockLayout, Layout, PixelRegion};

pub(super) fn draw_clock(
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
