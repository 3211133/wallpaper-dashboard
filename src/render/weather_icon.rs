//! Small vector weather icons, drawn with 4x4 supersampled anti-aliasing so
//! they stay crisp at any size without bundled images or emoji fonts.

use crate::layout::IconColors;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherIcon {
    Sun,
    PartlyCloudy,
    Cloud,
    Fog,
    Drizzle,
    Rain,
    Showers,
    Snow,
    Thunder,
}

/// Picks the icon from the label that starts the weather text
/// (for example "くもり 9° / 5°").
pub fn icon_for_weather(text: &str) -> Option<WeatherIcon> {
    let label = text.split_whitespace().next().unwrap_or("");
    // Longer labels first: "晴れ時々くもり" before "晴れ", "霧雨" before "霧".
    let table = [
        ("晴れ時々くもり", WeatherIcon::PartlyCloudy),
        ("晴れ", WeatherIcon::Sun),
        ("くもり", WeatherIcon::Cloud),
        ("霧雨", WeatherIcon::Drizzle),
        ("霧", WeatherIcon::Fog),
        ("にわか雨", WeatherIcon::Showers),
        ("雷雨", WeatherIcon::Thunder),
        ("雨", WeatherIcon::Rain),
        ("雪", WeatherIcon::Snow),
    ];
    table
        .iter()
        .find(|(prefix, _)| label.starts_with(prefix))
        .map(|(_, icon)| *icon)
}

use super::vector::{Layer, Shape};

/// Cloud outline in unit space, moved by (dx, dy) and scaled by `scale`.
fn cloud(dx: f32, dy: f32, scale: f32) -> Vec<Shape> {
    let point = |x: f32, y: f32| (dx + x * scale, dy + y * scale);
    let circle = |x: f32, y: f32, r: f32| {
        let (x, y) = point(x, y);
        Shape::Circle { x, y, r: r * scale }
    };
    let (x0, y0) = point(0.28, 0.66);
    let (x1, y1) = point(0.76, 0.66);
    vec![
        circle(0.32, 0.58, 0.17),
        circle(0.53, 0.47, 0.22),
        circle(0.73, 0.59, 0.15),
        Shape::Capsule {
            x0,
            y0,
            x1,
            y1,
            r: 0.12 * scale,
        },
    ]
}

fn sun(cx: f32, cy: f32, radius: f32, colors: &IconColors) -> Vec<Layer> {
    let rays = (0..8)
        .map(|index| {
            let angle = index as f32 * std::f32::consts::FRAC_PI_4;
            let (sin, cos) = angle.sin_cos();
            Shape::Capsule {
                x0: cx + cos * radius * 1.45,
                y0: cy + sin * radius * 1.45,
                x1: cx + cos * radius * 2.0,
                y1: cy + sin * radius * 2.0,
                r: radius * 0.16,
            }
        })
        .collect();
    vec![
        Layer {
            color: colors.sun,
            shapes: rays,
        },
        Layer {
            color: colors.sun,
            shapes: vec![Shape::Circle {
                x: cx,
                y: cy,
                r: radius,
            }],
        },
    ]
}

fn drops(positions: &[(f32, f32)], length: f32, width: f32, colors: &IconColors) -> Layer {
    Layer {
        color: colors.rain,
        shapes: positions
            .iter()
            .map(|&(x, y)| Shape::Capsule {
                x0: x,
                y0: y,
                x1: x - length * 0.35,
                y1: y + length,
                r: width,
            })
            .collect(),
    }
}

pub(super) fn layers(icon: WeatherIcon, colors: &IconColors) -> Vec<Layer> {
    let high_cloud = || cloud(0.0, -0.12, 1.0);
    match icon {
        WeatherIcon::Sun => sun(0.5, 0.5, 0.22, colors),
        WeatherIcon::Cloud => vec![Layer {
            color: colors.cloud,
            shapes: cloud(0.0, 0.0, 1.0),
        }],
        WeatherIcon::PartlyCloudy => {
            let mut layers = sun(0.36, 0.36, 0.15, colors);
            layers.push(Layer {
                color: colors.cloud,
                shapes: cloud(0.12, 0.14, 0.88),
            });
            layers
        }
        WeatherIcon::Fog => vec![Layer {
            color: colors.fog,
            shapes: [0.32, 0.5, 0.68]
                .iter()
                .enumerate()
                .map(|(index, &y)| {
                    let inset = if index == 1 { 0.08 } else { 0.16 };
                    Shape::Capsule {
                        x0: inset,
                        y0: y,
                        x1: 1.0 - inset,
                        y1: y,
                        r: 0.055,
                    }
                })
                .collect(),
        }],
        WeatherIcon::Drizzle => vec![
            Layer {
                color: colors.cloud,
                shapes: high_cloud(),
            },
            drops(
                &[(0.36, 0.76), (0.56, 0.76), (0.46, 0.88), (0.66, 0.88)],
                0.03,
                0.035,
                colors,
            ),
        ],
        WeatherIcon::Rain => vec![
            Layer {
                color: colors.cloud,
                shapes: high_cloud(),
            },
            drops(
                &[(0.38, 0.72), (0.56, 0.72), (0.74, 0.72)],
                0.18,
                0.04,
                colors,
            ),
        ],
        WeatherIcon::Showers => {
            let mut layers = sun(0.34, 0.28, 0.13, colors);
            layers.push(Layer {
                color: colors.cloud,
                shapes: cloud(0.1, -0.04, 0.88),
            });
            layers.push(drops(&[(0.44, 0.74), (0.64, 0.74)], 0.16, 0.04, colors));
            layers
        }
        WeatherIcon::Snow => vec![
            Layer {
                color: colors.cloud,
                shapes: high_cloud(),
            },
            Layer {
                color: colors.snow,
                shapes: [
                    (0.34, 0.76),
                    (0.54, 0.76),
                    (0.74, 0.76),
                    (0.44, 0.9),
                    (0.64, 0.9),
                ]
                .iter()
                .map(|&(x, y)| Shape::Circle { x, y, r: 0.05 })
                .collect(),
            },
        ],
        WeatherIcon::Thunder => vec![
            Layer {
                color: colors.dark_cloud,
                shapes: high_cloud(),
            },
            Layer {
                color: colors.sun,
                shapes: vec![
                    Shape::Triangle([(0.56, 0.6), (0.38, 0.8), (0.52, 0.8)]),
                    Shape::Triangle([(0.5, 0.76), (0.62, 0.76), (0.44, 0.98)]),
                ],
            },
        ],
    }
}

/// Draws `icon` into an RGB canvas inside the square at (x, y) with side `size`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn draw(
    pixels: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    x: i32,
    y: i32,
    size: i32,
    icon: WeatherIcon,
    colors: &IconColors,
) {
    super::vector::paint(
        pixels,
        canvas_width,
        canvas_height,
        x,
        y,
        size,
        &layers(icon, colors),
    );
}

#[cfg(test)]
mod tests {
    use super::{draw, icon_for_weather, WeatherIcon};

    #[test]
    fn labels_map_to_icons_with_longest_match_first() {
        assert_eq!(
            icon_for_weather("晴れ時々くもり 9° / 5°"),
            Some(WeatherIcon::PartlyCloudy)
        );
        assert_eq!(icon_for_weather("晴れ 9° / 5°"), Some(WeatherIcon::Sun));
        assert_eq!(icon_for_weather("霧雨 9° / 4°"), Some(WeatherIcon::Drizzle));
        assert_eq!(icon_for_weather("霧 9° / 4°"), Some(WeatherIcon::Fog));
        assert_eq!(
            icon_for_weather("にわか雨 7° / 5°"),
            Some(WeatherIcon::Showers)
        );
        assert_eq!(icon_for_weather("天気不明 7° / 5°"), None);
    }

    #[test]
    fn every_icon_paints_inside_its_square_only() {
        for icon in [
            WeatherIcon::Sun,
            WeatherIcon::PartlyCloudy,
            WeatherIcon::Cloud,
            WeatherIcon::Fog,
            WeatherIcon::Drizzle,
            WeatherIcon::Rain,
            WeatherIcon::Showers,
            WeatherIcon::Snow,
            WeatherIcon::Thunder,
        ] {
            let mut pixels = vec![0u8; 40 * 40 * 3];
            draw(
                &mut pixels,
                40,
                40,
                10,
                10,
                20,
                icon,
                &crate::layout::IconColors::default(),
            );
            let painted = |x: usize, y: usize| pixels[(y * 40 + x) * 3..][..3] != [0, 0, 0];
            assert!(
                (10..30).any(|y| (10..30).any(|x| painted(x, y))),
                "{icon:?} drew nothing"
            );
            assert!(
                (0..40).all(|x| !painted(x, 5) && !painted(x, 35)),
                "{icon:?} leaked"
            );
        }
    }
}
