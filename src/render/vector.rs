//! Small anti-aliased vector shapes for icons, drawn in a unit square.

#[derive(Debug, Clone, Copy)]
pub(super) enum Shape {
    Circle {
        x: f32,
        y: f32,
        r: f32,
    },
    /// A thick line with round ends.
    Capsule {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
    },
    /// Convex polygon given clockwise or counter-clockwise.
    Triangle([(f32, f32); 3]),
    /// Filled rectangle with corners rounded by `r`.
    RoundRect {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
    },
    /// Band between two circles, limited to points above `max_y`.
    Ring {
        x: f32,
        y: f32,
        outer: f32,
        inner: f32,
        max_y: f32,
    },
}

impl Shape {
    fn contains(self, px: f32, py: f32) -> bool {
        match self {
            Shape::Circle { x, y, r } => (px - x).powi(2) + (py - y).powi(2) <= r * r,
            Shape::Capsule { x0, y0, x1, y1, r } => {
                let (dx, dy) = (x1 - x0, y1 - y0);
                let length = dx * dx + dy * dy;
                let t = if length == 0.0 {
                    0.0
                } else {
                    (((px - x0) * dx + (py - y0) * dy) / length).clamp(0.0, 1.0)
                };
                let (cx, cy) = (x0 + t * dx, y0 + t * dy);
                (px - cx).powi(2) + (py - cy).powi(2) <= r * r
            }
            Shape::Triangle(points) => {
                let side = |(ax, ay): (f32, f32), (bx, by): (f32, f32)| {
                    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
                };
                let d0 = side(points[0], points[1]);
                let d1 = side(points[1], points[2]);
                let d2 = side(points[2], points[0]);
                (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
            }
            Shape::RoundRect { x0, y0, x1, y1, r } => {
                let cx = px.clamp(x0 + r, x1 - r);
                let cy = py.clamp(y0 + r, y1 - r);
                px >= x0
                    && px <= x1
                    && py >= y0
                    && py <= y1
                    && (px - cx).powi(2) + (py - cy).powi(2) <= r * r
            }
            Shape::Ring {
                x,
                y,
                outer,
                inner,
                max_y,
            } => {
                let distance = (px - x).powi(2) + (py - y).powi(2);
                py <= max_y && distance <= outer * outer && distance >= inner * inner
            }
        }
    }
}

/// Shapes painted together in one color; overlaps do not darken.
#[derive(Debug)]
pub(super) struct Layer {
    pub(super) color: [u8; 3],
    pub(super) shapes: Vec<Shape>,
}

/// Paints `layers`, given in a unit square, into the `size` square at (x, y)
/// with 4x4 supersampled edges. Later layers paint over earlier ones.
pub(super) fn paint(
    pixels: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    x: i32,
    y: i32,
    size: i32,
    layers: &[Layer],
) {
    if size < 4 {
        return;
    }
    const SAMPLES: i32 = 4;
    let scale = size as f32;
    for row in y.max(0)..(y + size).min(canvas_height as i32) {
        for column in x.max(0)..(x + size).min(canvas_width as i32) {
            let offset = (row as usize * canvas_width as usize + column as usize) * 3;
            for layer in layers {
                let mut covered = 0;
                for sample_y in 0..SAMPLES {
                    for sample_x in 0..SAMPLES {
                        let px = ((column - x) as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32)
                            / scale;
                        let py =
                            ((row - y) as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32) / scale;
                        if layer.shapes.iter().any(|shape| shape.contains(px, py)) {
                            covered += 1;
                        }
                    }
                }
                if covered == 0 {
                    continue;
                }
                let alpha = covered as u32;
                let total = (SAMPLES * SAMPLES) as u32;
                for channel in 0..3 {
                    let base = u32::from(pixels[offset + channel]);
                    let color = u32::from(layer.color[channel]);
                    pixels[offset + channel] =
                        ((color * alpha + base * (total - alpha)) / total) as u8;
                }
            }
        }
    }
}
