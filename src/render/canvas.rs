//! RGB pixel buffer with rectangle, bitmap-digit and system-font text drawing.

use super::text_cache::TextCache;
use super::vector::Layer;
use crate::platform::system_font::TextRegion;
pub(super) use crate::platform::system_font::{TextAlign, TextStyle};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) struct Canvas {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: Vec<u8>,
    /// Typeface for `system_text` and friends (the layout's `font`).
    pub(super) text_face: &'static str,
    /// Text drawn by earlier updates, reused where nothing changed.
    pub(super) text_cache: Option<super::text_cache::TextCache>,
    /// Where the drawing is: (component, part), e.g. a week's day column.
    pub(super) order: (usize, usize),
    /// Only note the frames; paint nothing (see `recorded_frames`).
    record_only: bool,
    recorded: Vec<Frame>,
    /// Keeps the static layer's later frames on top while dynamic parts are
    /// drawn (see `OverlapGuard`).
    pub(super) guard: Option<OverlapGuard>,
}

/// A frame in the static layer and its place in the drawing order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    order: (usize, usize),
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

/// The static layer's frames are all drawn before any dynamic part, while
/// the one-pass drawing put each frame after the parts that come before it
/// in the layout. Where a dynamic part runs past its own area (big date
/// digits in a narrow portrait column, a clock wider than its region), the
/// later frame used to cover the overflow. After each part, the guard copies
/// the static pixels back into the later frames the part touched, which
/// gives the same picture as before.
pub(super) struct OverlapGuard {
    static_pixels: Vec<u8>,
    frames: Vec<Frame>,
    touched: Option<(i32, i32, i32, i32)>,
}

impl OverlapGuard {
    pub(super) fn new(static_pixels: Vec<u8>, frames: Vec<Frame>) -> Self {
        OverlapGuard {
            static_pixels,
            frames,
            touched: None,
        }
    }
}

impl Canvas {
    pub(super) fn new(width: u32, height: u32, color: [u8; 3]) -> Self {
        let mut pixels = vec![0; width as usize * height as usize * 3];
        for pixel in pixels.as_chunks_mut::<3>().0 {
            *pixel = color;
        }
        Self {
            width,
            height,
            pixels,
            text_face: crate::platform::system_font::BUNDLED_FACE,
            text_cache: None,
            order: (0, 0),
            record_only: false,
            recorded: Vec::new(),
            guard: None,
        }
    }

    /// A canvas that paints nothing and only notes where frames go.
    pub(super) fn recorder(width: u32, height: u32) -> Self {
        let mut canvas = Canvas::new(0, 0, [0; 3]);
        canvas.width = width;
        canvas.height = height;
        canvas.record_only = true;
        canvas
    }

    pub(super) fn recorded_frames(self) -> Vec<Frame> {
        self.recorded
    }

    /// Notes that pixels in this box may have changed.
    pub(super) fn touch(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let Some(guard) = self.guard.as_mut() else {
            return;
        };
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = x.saturating_add(width).min(self.width as i32);
        let y1 = y.saturating_add(height).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        guard.touched = Some(match guard.touched {
            Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
            None => (x0, y0, x1, y1),
        });
    }

    /// Ends the current part: later frames it drew into get their static
    /// pixels back. Then moves on to `next`.
    pub(super) fn set_order(&mut self, next: (usize, usize)) {
        if let Some(guard) = self.guard.as_mut() {
            if let Some((tx0, ty0, tx1, ty1)) = guard.touched.take() {
                let row_width = self.width as usize * 3;
                for frame in guard.frames.iter().filter(|frame| frame.order > self.order) {
                    let x0 = frame.x0.max(tx0);
                    let y0 = frame.y0.max(ty0);
                    let x1 = frame.x1.min(tx1);
                    let y1 = frame.y1.min(ty1);
                    if x0 >= x1 || y0 >= y1 {
                        continue;
                    }
                    for row in y0..y1 {
                        let start = row as usize * row_width + x0 as usize * 3;
                        let end = row as usize * row_width + x1 as usize * 3;
                        self.pixels[start..end].copy_from_slice(&guard.static_pixels[start..end]);
                    }
                }
            }
        }
        self.order = next;
    }

    pub(super) fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: [u8; 3]) {
        if self.record_only {
            return;
        }
        self.touch(x, y, width, height);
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

    /// Square box: a `border`-pixel outline in `line`, filled with `fill`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frame(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        border: i32,
        line: [u8; 3],
        fill: [u8; 3],
    ) {
        self.record_frame(x, y, width, height);
        self.rect(x, y, width, height, line);
        self.rect(
            x + border,
            y + border,
            width - border * 2,
            height - border * 2,
            fill,
        );
    }

    /// A `border`-pixel outline in `line`, leaving the inside as it is.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn outline(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        border: i32,
        line: [u8; 3],
    ) {
        self.record_frame(x, y, width, height);
        let border = border.min(width / 2).min(height / 2).max(0);
        self.rect(x, y, width, border, line);
        self.rect(x, y + height - border, width, border, line);
        self.rect(x, y + border, border, height - border * 2, line);
        self.rect(
            x + width - border,
            y + border,
            border,
            height - border * 2,
            line,
        );
    }

    fn record_frame(&mut self, x: i32, y: i32, width: i32, height: i32) {
        if self.guard.is_none() {
            self.recorded.push(Frame {
                order: self.order,
                x0: x.max(0),
                y0: y.max(0),
                x1: x.saturating_add(width).min(self.width as i32),
                y1: y.saturating_add(height).min(self.height as i32),
            });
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

    /// Width of `value` drawn by `text`, without the gap after the last
    /// character.
    pub(super) fn text_width(value: &str, scale: i32) -> i32 {
        (value.chars().count() as i32 * 6 - 1).max(0) * scale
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
            TextStyle {
                face: self.text_face,
                ..TextStyle::regular(align)
            },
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
        if self.record_only {
            return Ok(());
        }
        let region = crate::platform::system_font::text_region(
            self.width,
            self.height,
            x,
            y,
            max_width,
            font_height,
            value,
        );
        if let Some(region) = region {
            self.touch(region.left, region.top, region.width, region.height);
        }
        let (Some(region), Some(cache)) = (region, self.text_cache.as_mut()) else {
            return crate::platform::system_font::draw_text(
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
            );
        };
        let key = TextCache::entry_key(
            (
                "text",
                value,
                style.face,
                style.weight,
                style.align as u8,
                font_height,
                color,
            ),
            region,
            &self.pixels,
            self.width,
        );
        if cache.restore(key, region, &mut self.pixels, self.width) {
            return Ok(());
        }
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
        )?;
        cache.remember(key, region, &self.pixels, self.width);
        Ok(())
    }
}

impl Canvas {
    /// Paints vector icon `layers` into the `size` square at (x, y), or
    /// copies the same icon over the same pixels from an earlier update.
    pub(super) fn paint_icon(&mut self, x: i32, y: i32, size: i32, layers: &[Layer]) {
        let left = x.max(0);
        let top = y.max(0);
        let width = (x + size).min(self.width as i32) - left;
        let height = (y + size).min(self.height as i32) - top;
        let paint = |canvas: &mut Canvas| {
            super::vector::paint(
                &mut canvas.pixels,
                canvas.width,
                canvas.height,
                x,
                y,
                size,
                layers,
            )
        };
        if size >= 4 {
            self.touch(x, y, size, size);
        }
        if size < 4 || width <= 0 || height <= 0 || self.text_cache.is_none() {
            return paint(self);
        }
        let region = TextRegion {
            left,
            top,
            width,
            height,
        };
        // The shapes' coordinates print exactly, so their text identifies
        // the icon, its colors and its offset within the square.
        let key = TextCache::entry_key(
            ("icon", x - left, y - top, size, format!("{layers:?}")),
            region,
            &self.pixels,
            self.width,
        );
        let width_now = self.width;
        let cache = self.text_cache.as_mut().expect("checked above");
        if cache.restore(key, region, &mut self.pixels, width_now) {
            return;
        }
        paint(self);
        if let Some(cache) = self.text_cache.as_mut() {
            cache.remember(key, region, &self.pixels, width_now);
        }
    }
}

/// Outline width of panels and day cells.
pub(super) fn frame_width(canvas_height: i32) -> i32 {
    (canvas_height / 540).max(2)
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

/// Whether the 5x7 bitmap digits can draw `character`.
pub(crate) fn has_pixel_glyph(character: char) -> bool {
    character == '?' || glyph(character) != glyph('?')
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
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        '°' => [12, 18, 18, 12, 0, 0, 0],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
