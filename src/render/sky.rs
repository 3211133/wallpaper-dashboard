//! "Today's sky" panel: rain chance, sunrise, sunset and the moon.

use super::canvas::{frame_width, mix, percentage_pixels, Canvas};
use super::Pass;
use crate::calendar::CalendarDate;
use crate::clock::LocalDateTime;
use crate::data::{CalendarSnapshot, DaySky};
use crate::layout::{Layout, PixelRegion, SkyLayout, MOON_PHASES, MOON_PHASE_ENDS};
use std::error::Error;

type AppResult<T> = Result<T, Box<dyn Error>>;

const SYNODIC_MONTH_DAYS: f64 = 29.530_588_861;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_sky(
    canvas: &mut Canvas,
    region: PixelRegion,
    padding: i32,
    layout: &Layout,
    sky_layout: &SkyLayout,
    calendar: Option<&CalendarSnapshot>,
    clock: LocalDateTime,
    canvas_height: i32,
    pass: Pass,
) -> AppResult<()> {
    let font = percentage_pixels(sky_layout.font_size, canvas_height);
    let x = region.x + padding;
    let width = (region.width - padding * 2).max(1);
    if pass.draws_static() {
        canvas.frame(
            region.x,
            region.y,
            region.width,
            region.height,
            frame_width(canvas_height),
            layout.panel,
            layout.background,
        );
        canvas.system_text(
            x,
            region.y + padding,
            width,
            font,
            layout.accent,
            &sky_layout.title,
        )?;
    }

    let today = CalendarDate {
        year: clock.year,
        month: clock.month as u8,
        day: clock.day as u8,
    };
    let sky: Option<DaySky> = calendar.and_then(|snapshot| {
        snapshot
            .days
            .iter()
            .find(|day| day.date == today)
            .and_then(|day| day.sky)
    });
    let age = moon_age_at_local_noon(clock);

    let top = region.y + padding + font + padding;
    let bottom = region.y + region.height - padding;
    let rows = 4;
    let row_height = ((bottom - top) / rows).max(1);
    let scale = (row_height * 2 / 5 / 7).max(1);
    let divider = layout.panel;
    let time = |value: Option<(u8, u8)>| match value {
        Some((hour, minute)) => format!("{hour:02}:{minute:02}"),
        None => "--:--".to_owned(),
    };
    let rain = sky.and_then(|sky| sky.rain);
    let entries: [(&str, String, [u8; 3]); 4] = [
        (
            &sky_layout.rain_label,
            rain.map(|rain| format!("{rain}%"))
                .unwrap_or_else(|| "--%".to_owned()),
            if rain.is_some_and(|rain| rain >= sky_layout.rain_highlight_at) {
                layout.saturday
            } else {
                layout.text
            },
        ),
        (
            &sky_layout.sunrise_label,
            time(sky.map(|sky| sky.sunrise)),
            layout.text,
        ),
        (
            &sky_layout.sunset_label,
            time(sky.map(|sky| sky.sunset)),
            layout.text,
        ),
        (
            moon_phase_name(age, &sky_layout.moon_names),
            format!("{age:.1}"),
            layout.text,
        ),
    ];
    for (index, (label, value, color)) in entries.iter().enumerate() {
        let row_top = top + index as i32 * row_height;
        let middle = row_top + row_height / 2;
        // Dividers and the first three labels are fixed; the moon's label
        // is its phase name, which changes.
        let label_is_static = index < 3;
        if pass.draws_static() {
            if index > 0 {
                canvas.rect(x, row_top, width, 1, divider);
            }
            if label_is_static {
                canvas.system_text(
                    x,
                    middle - font * 3 / 5,
                    width / 2,
                    font,
                    layout.muted,
                    label,
                )?;
            }
        }
        if !pass.draws_dynamic() {
            continue;
        }
        if !label_is_static {
            canvas.system_text(
                x,
                middle - font * 3 / 5,
                width / 2,
                font,
                layout.muted,
                label,
            )?;
        }
        let value_width = value.chars().count() as i32 * 6 * scale - scale;
        let value_x = x + width - value_width;
        canvas.text(value_x, middle - 7 * scale / 2, value, scale, *color);
        if index == 3 {
            let radius = 9 * scale / 2;
            draw_moon(
                canvas,
                (value_x - scale * 3 - radius) as f32,
                middle as f32,
                radius as f32,
                age,
                mix(layout.background, layout.muted, 1, 3),
                layout.icons.moon,
            );
        }
    }
    Ok(())
}

/// Moon age in days at noon today (the Japanese almanac convention).
fn moon_age_at_local_noon(clock: LocalDateTime) -> f64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let minutes_to_noon = 720.0 - (f64::from(clock.hour) * 60.0 + f64::from(clock.minute));
    moon_age(now + minutes_to_noon * 60.0)
}

/// Days since the last new moon. New moons follow Meeus, "Astronomical
/// Algorithms" ch. 49, with the four largest periodic terms (about an hour).
fn moon_age(unix_seconds: f64) -> f64 {
    let julian_day = unix_seconds / 86_400.0 + 2_440_587.5;
    let new_moon = |k: f64| {
        let radians = |degrees: f64| degrees.to_radians();
        let sun_anomaly = radians(2.5534 + 29.105_356_70 * k);
        let moon_anomaly = radians(201.5643 + 385.816_935_28 * k);
        let latitude_argument = radians(160.7108 + 390.670_502_84 * k);
        2_451_550.097_66 + SYNODIC_MONTH_DAYS * k - 0.4072 * moon_anomaly.sin()
            + 0.17241 * sun_anomaly.sin()
            + 0.01608 * (2.0 * moon_anomaly).sin()
            + 0.01039 * (2.0 * latitude_argument).sin()
    };
    let estimate = ((julian_day - 2_451_550.097_66) / SYNODIC_MONTH_DAYS).floor();
    let last = [estimate + 1.0, estimate, estimate - 1.0]
        .into_iter()
        .map(new_moon)
        .find(|time| *time <= julian_day)
        .unwrap_or_else(|| new_moon(estimate - 2.0));
    julian_day - last
}

/// The layout's name for the moon's age; past the last waning crescent it
/// is new again.
fn moon_phase_name(age: f64, names: &[String; MOON_PHASES]) -> &str {
    if age >= 28.0 {
        return &names[0];
    }
    let index = MOON_PHASE_ENDS
        .iter()
        .position(|end| age < *end)
        .unwrap_or(MOON_PHASES - 1);
    &names[index]
}

/// Moon disc lit as seen from the northern hemisphere: waxing from the right.
fn draw_moon(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    radius: f32,
    age: f64,
    dark: [u8; 3],
    light: [u8; 3],
) {
    const SAMPLES: i32 = 4;
    let phase = (age / SYNODIC_MONTH_DAYS) as f32;
    let terminator = (phase * std::f32::consts::TAU).cos();
    let waxing = phase < 0.5;
    let left = (cx - radius).floor() as i32;
    let top = (cy - radius).floor() as i32;
    let size = (radius * 2.0).ceil() as i32 + 1;
    canvas.touch(left, top, size, size);
    for row in top.max(0)..(top + size).min(canvas.height as i32) {
        for column in left.max(0)..(left + size).min(canvas.width as i32) {
            let (mut disc, mut lit) = (0u32, 0u32);
            for sample_y in 0..SAMPLES {
                for sample_x in 0..SAMPLES {
                    let dx = column as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32 - cx;
                    let dy = row as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32 - cy;
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    disc += 1;
                    let half_width = (radius * radius - dy * dy).sqrt();
                    let is_lit = if waxing {
                        dx > half_width * terminator
                    } else {
                        dx < -half_width * terminator
                    };
                    if is_lit {
                        lit += 1;
                    }
                }
            }
            if disc == 0 {
                continue;
            }
            let total = (SAMPLES * SAMPLES) as u32;
            let offset = (row as usize * canvas.width as usize + column as usize) * 3;
            for channel in 0..3 {
                let target = u32::from(canvas.pixels[offset + channel]);
                canvas.pixels[offset + channel] = ((u32::from(light[channel]) * lit
                    + u32::from(dark[channel]) * (disc - lit)
                    + target * (total - disc))
                    / total) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{moon_age, moon_phase_name};
    use crate::layout::DEFAULT_MOON_NAMES;

    #[test]
    fn moon_age_follows_known_phases() {
        // Full moon 2026-12-24 01:28 UTC; new moon 2026-12-09 00:52 UTC.
        let full = moon_age(1_798_075_680.0);
        assert!((14.2..15.6).contains(&full), "{full}");
        let names = DEFAULT_MOON_NAMES.map(str::to_owned);
        assert_eq!(moon_phase_name(full, &names), "満月");
        assert_eq!(moon_phase_name(0.5, &names), "新月");
        assert_eq!(moon_phase_name(27.0, &names), "有明月");
        assert_eq!(moon_phase_name(29.0, &names), "新月");
        // An hour after that new moon, and noon JST a week later.
        let after_new = moon_age(1_796_777_520.0 + 3_600.0);
        assert!((0.0..0.15).contains(&after_new), "{after_new}");
        let week_later = moon_age(1_796_777_520.0 + 7.0 * 86_400.0 + 7_680.0);
        assert!((7.0..7.2).contains(&week_later), "{week_later}");
    }
}
