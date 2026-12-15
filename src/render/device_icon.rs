//! Line-art pictures of Bluetooth device kinds for the battery display.

use super::vector::{paint, Layer, Shape};
use crate::devices::DeviceKind;

fn round_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Shape {
    Shape::RoundRect { x0, y0, x1, y1, r }
}

fn line(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Shape {
    Shape::Capsule { x0, y0, x1, y1, r }
}

/// Shapes in `color`, with holes cut out in `background`.
fn layers(kind: DeviceKind, color: [u8; 3], background: [u8; 3]) -> Vec<Layer> {
    match kind {
        DeviceKind::Keyboard => {
            let mut keys = Vec::new();
            for (row, y) in [0.33f32, 0.45].into_iter().enumerate() {
                let shift = row as f32 * 0.04;
                for column in 0..6 {
                    let x = 0.14 + shift + column as f32 * 0.12;
                    keys.push(round_rect(x, y, x + 0.08, y + 0.08, 0.015));
                }
            }
            keys.push(round_rect(0.28, 0.58, 0.72, 0.66, 0.015));
            vec![
                Layer {
                    color,
                    shapes: vec![round_rect(0.04, 0.24, 0.96, 0.76, 0.08)],
                },
                Layer {
                    color: background,
                    shapes: keys,
                },
            ]
        }
        DeviceKind::Mouse => vec![
            Layer {
                color,
                shapes: vec![round_rect(0.27, 0.06, 0.73, 0.94, 0.23)],
            },
            Layer {
                color: background,
                shapes: vec![
                    line(0.5, 0.08, 0.5, 0.42, 0.022),
                    line(0.27, 0.42, 0.73, 0.42, 0.022),
                ],
            },
            Layer {
                color,
                shapes: vec![line(0.5, 0.2, 0.5, 0.29, 0.04)],
            },
        ],
        DeviceKind::Headphones => vec![Layer {
            color,
            shapes: vec![
                Shape::Ring {
                    x: 0.5,
                    y: 0.56,
                    outer: 0.41,
                    inner: 0.33,
                    max_y: 0.6,
                },
                round_rect(0.07, 0.52, 0.29, 0.92, 0.07),
                round_rect(0.71, 0.52, 0.93, 0.92, 0.07),
            ],
        }],
        DeviceKind::Gamepad => vec![
            Layer {
                color,
                shapes: vec![
                    line(0.27, 0.44, 0.73, 0.44, 0.19),
                    line(0.27, 0.5, 0.17, 0.78, 0.12),
                    line(0.73, 0.5, 0.83, 0.78, 0.12),
                ],
            },
            Layer {
                color: background,
                shapes: vec![
                    line(0.2, 0.45, 0.36, 0.45, 0.028),
                    line(0.28, 0.37, 0.28, 0.53, 0.028),
                    Shape::Circle {
                        x: 0.68,
                        y: 0.39,
                        r: 0.04,
                    },
                    Shape::Circle {
                        x: 0.77,
                        y: 0.49,
                        r: 0.04,
                    },
                ],
            },
        ],
        // The Bluetooth rune.
        DeviceKind::Other => vec![Layer {
            color,
            shapes: vec![
                line(0.5, 0.1, 0.5, 0.9, 0.045),
                line(0.5, 0.1, 0.72, 0.3, 0.045),
                line(0.72, 0.3, 0.3, 0.7, 0.045),
                line(0.3, 0.3, 0.72, 0.7, 0.045),
                line(0.72, 0.7, 0.5, 0.9, 0.045),
            ],
        }],
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    pixels: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    x: i32,
    y: i32,
    size: i32,
    kind: DeviceKind,
    color: [u8; 3],
    background: [u8; 3],
) {
    paint(
        pixels,
        canvas_width,
        canvas_height,
        x,
        y,
        size,
        &layers(kind, color, background),
    );
}
