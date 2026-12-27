//! The moon: its age at local noon, the almanac name for it, and a
//! supersampled disc lit by that age.

use super::canvas::Canvas;
use crate::clock::LocalDateTime;
use crate::layout::{MOON_PHASES, MOON_PHASE_ENDS};

const SYNODIC_MONTH_DAYS: f64 = 29.530_588_861;

/// Moon age in days at local noon on the clock's date (the Japanese almanac
/// convention). From the date, not the wall clock, so the same input always
/// gives the same moon.
pub(super) fn moon_age_at_local_noon(clock: LocalDateTime) -> f64 {
    let days = crate::data::ical::days_from_civil(
        i64::from(clock.year),
        i64::from(clock.month),
        i64::from(clock.day),
    );
    let local_noon = days * 86_400 + 12 * 3_600;
    let utc_noon = local_noon - crate::clock::local_utc_offset_minutes() * 60;
    moon_age(utc_noon as f64)
}

/// Days since the last new moon. New moons follow Meeus, "Astronomical
/// Algorithms" ch. 49, with the four largest periodic terms (about an hour).
pub(super) fn moon_age(unix_seconds: f64) -> f64 {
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
pub(super) fn moon_phase_name(age: f64, names: &[String; MOON_PHASES]) -> &str {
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
pub(super) fn draw_moon(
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
