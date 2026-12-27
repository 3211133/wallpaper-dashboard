//! Draws the dashboard: resolves the layout tree into regions and hands each
//! region to its component.

mod battery;
mod canvas;
mod clock;
mod device_icon;
mod news;
mod output;
mod sky;
mod static_layer;
mod system;
mod template;
mod text_cache;
mod vector;
pub mod weather_icon;
mod week;

use crate::calendar::{three_weeks, CalendarDate};
use crate::clock::LocalDateTime;
use crate::config::Config;
use crate::data::CalendarSnapshot;
use crate::layout::{Layout, NodeKind};
use canvas::{percentage_pixels, Canvas};
use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) use canvas::has_pixel_glyph;

type AppResult<T> = Result<T, Box<dyn Error>>;

/// Which parts of the components to draw. The static parts depend only on
/// the layout and the screen size, so they are drawn once per resolution
/// and kept as raw pixels (see `static_layer`); the dynamic parts are drawn
/// over them on every update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pass {
    Static,
    Dynamic,
    /// Both, component by component, as before the split. Only used to
    /// check that splitting does not change any pixel.
    #[cfg(test)]
    Both,
}

impl Pass {
    pub(crate) fn draws_static(self) -> bool {
        self != Pass::Dynamic
    }

    pub(crate) fn draws_dynamic(self) -> bool {
        self != Pass::Static
    }
}

/// How the static layer was obtained, and how long each step took.
pub struct RenderReport {
    pub static_layer: StaticLayerOutcome,
    /// Strings copied from the text cache, and strings drawn by Windows.
    pub text_reused: usize,
    pub text_drawn: usize,
    /// Why the text cache could not be saved, if it could not.
    pub text_not_saved: Option<String>,
    pub static_elapsed: Duration,
    pub dynamic_elapsed: Duration,
    pub write_elapsed: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StaticLayerOutcome {
    /// Read from the cache file.
    Loaded,
    /// Drawn now and saved; the text says why the file was not used.
    Created(String),
    /// Drawn now; saving it failed, so the next update draws it again.
    NotSaved(String),
    /// No cache folder was given.
    Uncached,
}

pub struct RenderInput<'a> {
    pub config: &'a Config,
    pub calendar: Option<&'a CalendarSnapshot>,
    pub clock: LocalDateTime,
    pub bluetooth_batteries: &'a [crate::platform::bluetooth_battery::BluetoothBattery],
    pub system_stats: &'a crate::platform::system_stats::SystemStats,
    pub layout: &'a Layout,
}

/// Draws the dashboard into `path`. With `cache_dir`, the static layer for
/// this resolution is read from there, or drawn and saved there when it is
/// missing, damaged or made for another layout, font or program.
pub fn render_image(
    input: &RenderInput,
    cache_dir: Option<&Path>,
    path: &Path,
) -> AppResult<RenderReport> {
    let (canvas, mut report) = compose(input, cache_dir)?;
    let started = Instant::now();
    output::write_image_atomic(&canvas, path)?;
    report.write_elapsed = started.elapsed();
    Ok(report)
}

/// The finished picture: the static layer with the dynamic parts on top.
fn compose(input: &RenderInput, cache_dir: Option<&Path>) -> AppResult<(Canvas, RenderReport)> {
    let started = Instant::now();
    let (mut canvas, static_layer) = match cache_dir {
        Some(dir) => static_layer::load_or_create(dir, input.config, input.layout, || {
            draw_static_layer(input)
        })?,
        None => (draw_static_layer(input)?, StaticLayerOutcome::Uncached),
    };
    canvas.guard = Some(canvas::OverlapGuard::new(
        canvas.pixels.clone(),
        static_frames(input)?,
    ));
    let static_elapsed = started.elapsed();
    let started = Instant::now();
    canvas.text_cache = cache_dir.map(|dir| {
        text_cache::TextCache::load(
            text_cache::cache_path(dir, input.config.width, input.config.height),
            static_layer::program_key(),
        )
    });
    draw(&mut canvas, input, Pass::Dynamic)?;
    canvas.guard = None;
    let (text_reused, text_drawn, text_not_saved) = match canvas.text_cache.take() {
        Some(cache) => (cache.hits, cache.misses, cache.save().err()),
        None => (0, 0, None),
    };
    Ok((
        canvas,
        RenderReport {
            static_layer,
            text_reused,
            text_drawn,
            text_not_saved,
            static_elapsed,
            dynamic_elapsed: started.elapsed(),
            write_elapsed: Duration::ZERO,
        },
    ))
}

fn blank_canvas(input: &RenderInput) -> Canvas {
    let mut canvas = Canvas::new(
        input.config.width,
        input.config.height,
        input.layout.background,
    );
    // Text styles take a 'static face; one render per process, so the
    // small leak is fine.
    canvas.text_face = Box::leak(input.layout.font.clone().into_boxed_str());
    canvas
}

/// Where the static layer's frames are and in which order the one-pass
/// drawing put them, without painting anything.
fn static_frames(input: &RenderInput) -> AppResult<Vec<canvas::Frame>> {
    let mut recorder = Canvas::recorder(input.config.width, input.config.height);
    draw(&mut recorder, input, Pass::Static)?;
    Ok(recorder.recorded_frames())
}

fn draw_static_layer(input: &RenderInput) -> AppResult<Canvas> {
    let mut canvas = blank_canvas(input);
    draw(&mut canvas, input, Pass::Static)?;
    Ok(canvas)
}

fn draw(canvas: &mut Canvas, input: &RenderInput, pass: Pass) -> AppResult<()> {
    let config = input.config;
    let layout = input.layout;
    let clock = input.clock;
    let calendar = input.calendar;
    let height = config.height as i32;
    let placed = layout.resolve(config.width, config.height)?;
    let padding = match layout.inner_padding {
        Some(padding) => percentage_pixels(padding, height),
        None => (height / 100).clamp(4, 10),
    };
    let today = CalendarDate {
        year: clock.year,
        month: clock.month as u8,
        day: clock.day as u8,
    };
    let dates = three_weeks(today, layout.week_start);
    let dynamic = pass.draws_dynamic();

    for (index, item) in placed.iter().enumerate() {
        canvas.set_order((index + 1, 0));
        let region = item.region;
        match item.kind {
            NodeKind::Battery(battery) if dynamic => battery::draw_bluetooth_battery_header(
                canvas,
                region,
                padding,
                layout,
                battery,
                percentage_pixels(battery.font_size, height),
                input.bluetooth_batteries,
            )?,
            NodeKind::Clock(clock_layout) if dynamic => {
                clock::draw_clock(canvas, region, padding, layout, clock_layout, clock, height)?
            }
            NodeKind::Week(week) => week::draw_week(
                canvas,
                region,
                padding,
                layout,
                week,
                &dates,
                today,
                calendar,
                &config.holidays,
                height,
                pass,
            )?,
            NodeKind::Days(days) => template::draw_days(
                canvas,
                region,
                padding,
                layout,
                days,
                &dates,
                today,
                calendar,
                &config.holidays,
                height,
                pass,
            )?,
            NodeKind::News(news) => news::draw_news(
                canvas, region, padding, layout, news, calendar, height, pass,
            )?,
            NodeKind::Sky(sky_layout) => sky::draw_sky(
                canvas, region, padding, layout, sky_layout, calendar, clock, height, pass,
            )?,
            NodeKind::System(system_layout) if dynamic => system::draw_system(
                canvas,
                region,
                padding,
                layout,
                system_layout,
                percentage_pixels(system_layout.font_size, height),
                input.system_stats,
            )?,
            _ => {}
        }
    }
    canvas.set_order((usize::MAX, 0));
    Ok(())
}

#[cfg(test)]
mod tests;
