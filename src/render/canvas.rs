//! RGB pixel buffer with rectangle, bitmap-digit and system-font text drawing.

pub(super) use crate::platform::system_font::{TextAlign, TextStyle};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) struct Canvas {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: Vec<u8>,
}

impl Canvas {
    pub(super) fn new(width: u32, height: u32, color: [u8; 3]) -> Self {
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

    pub(super) fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: [u8; 3]) {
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

    /// Filled rectangle with anti-aliased corners of `radius` pixels.
    pub(super) fn round_rect(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        radius: i32,
        color: [u8; 3],
    ) {
        let radius = radius.clamp(0, width.min(height) / 2);
        if radius == 0 {
            self.rect(x, y, width, height, color);
            return;
        }
        // Straight parts first, then the four corners pixel by pixel.
        self.rect(x + radius, y, width - radius * 2, height, color);
        self.rect(x, y + radius, radius, height - radius * 2, color);
        self.rect(
            x + width - radius,
            y + radius,
            radius,
            height - radius * 2,
            color,
        );
        const SAMPLES: i32 = 4;
        let r = radius as f32;
        let corners = [
            (x, y, x + radius, y + radius),
            (x + width - radius, y, x + width - radius, y + radius),
            (x, y + height - radius, x + radius, y + height - radius),
            (
                x + width - radius,
                y + height - radius,
                x + width - radius,
                y + height - radius,
            ),
        ];
        for (left, top, center_x, center_y) in corners {
            for row in top.max(0)..(top + radius).min(self.height as i32) {
                for column in left.max(0)..(left + radius).min(self.width as i32) {
                    let mut covered = 0;
                    for sample_y in 0..SAMPLES {
                        for sample_x in 0..SAMPLES {
                            let px = column as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32;
                            let py = row as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32;
                            let dx = px - center_x as f32;
                            let dy = py - center_y as f32;
                            if dx * dx + dy * dy <= r * r {
                                covered += 1;
                            }
                        }
                    }
                    if covered == 0 {
                        continue;
                    }
                    let total = (SAMPLES * SAMPLES) as u32;
                    let offset = (row as usize * self.width as usize + column as usize) * 3;
                    let covered = covered as u32;
                    for (target, value) in self.pixels[offset..offset + 3].iter_mut().zip(color) {
                        *target = ((u32::from(value) * covered
                            + u32::from(*target) * (total - covered))
                            / total) as u8;
                    }
                }
            }
        }
    }

    pub(super) fn text(&mut self, x: i32, y: i32, value: &str, scale: i32, color: [u8; 3]) {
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

    pub(super) fn system_text(
        &mut self,
        x: i32,
        y: i32,
        max_width: i32,
        font_height: i32,
        color: [u8; 3],
        value: &str,
    ) -> AppResult<()> {
        self.aligned_text(x, y, max_width, font_height, color, value, TextAlign::Left)
    }

    /// Like `system_text`, but the text ends at the right edge of the box.
    pub(super) fn system_text_right(
        &mut self,
        x: i32,
        y: i32,
        max_width: i32,
        font_height: i32,
        color: [u8; 3],
        value: &str,
    ) -> AppResult<()> {
        self.aligned_text(x, y, max_width, font_height, color, value, TextAlign::Right)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn aligned_text(
        &mut self,
        x: i32,
        y: i32,
        max_width: i32,
        font_height: i32,
        color: [u8; 3],
        value: &str,
        align: TextAlign,
    ) -> AppResult<()> {
        self.styled_text(
            x,
            y,
            max_width,
            font_height,
            color,
            value,
            TextStyle::regular(align),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn styled_text(
        &mut self,
        x: i32,
        y: i32,
        max_width: i32,
        font_height: i32,
        color: [u8; 3],
        value: &str,
        style: TextStyle,
    ) -> AppResult<()> {
        crate::platform::system_font::draw_text(
            &mut self.pixels,
            self.width,
            self.height,
            x,
            y,
            max_width,
            font_height,
            color,
            value,
            style,
        )
    }
}

/// Corner radius of panels and large cells.
pub(super) fn corner_radius(canvas_height: i32) -> i32 {
    (canvas_height / 120).max(4)
}

/// `numerator / denominator` of the way from `from` to `to`.
pub(super) fn mix(from: [u8; 3], to: [u8; 3], numerator: u16, denominator: u16) -> [u8; 3] {
    std::array::from_fn(|channel| {
        ((u16::from(from[channel]) * (denominator - numerator)
            + u16::from(to[channel]) * numerator)
            / denominator) as u8
    })
}

pub(super) fn percentage_pixels(value: u32, canvas_height: i32) -> i32 {
    ((u64::from(value) * canvas_height as u64 + 5_000) / 10_000).max(1) as i32
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_calendar_line(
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

/// 5x7 bitmap glyphs for the clock, dates and battery levels.
fn glyph(character: char) -> [u8; 7] {
    match character {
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
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '%' => [25, 26, 2, 4, 8, 11, 19],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        'd' => [1, 1, 13, 19, 17, 17, 15],
        'h' => [16, 16, 22, 25, 17, 17, 17],
        'm' => [0, 0, 26, 21, 21, 17, 17],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
