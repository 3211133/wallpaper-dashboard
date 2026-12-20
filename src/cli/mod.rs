//! Command-line entry point.
//!
//! - `args`: option parsing and help text.
//! - `render`: collects the inputs of one render and draws it.
//! - `update_state`: decides whether the wallpaper on screen is current.

mod args;
mod render;
mod update_state;

use crate::config::{fits_render_limits, initialize, WallpaperMode};
use crate::data::refresh;
use crate::layout::source;
use crate::logging::Logger;
use crate::platform::scheduler;
use crate::platform::wallpaper::{
    current_wallpaper_path, set_wallpaper, DesktopWallpaper, Monitor,
};
use args::{
    ensure_no_extra, parse_data_refresh_options, parse_data_schedule_options, parse_options,
    parse_schedule_options, print_help, Options,
};
use render::{read_render_inputs, render_command, render_loaded_inputs, RenderInputs};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use update_state::{update_fingerprint, update_is_current, write_update_state};

type AppResult<T> = Result<T, Box<dyn Error>>;
const DEFAULT_CONFIG: &str = "dashboard.ini";
const DEFAULT_OUTPUT: &str = "wallpaper.png";
const DEFAULT_LAYOUT_SOURCE: &str = "layouts/calendar-dashboard.xml";
const DEFAULT_LAYOUT_IR: &str = "layouts/calendar-dashboard.compiled.xml";

pub fn run(args: &[String], logger: &mut Logger) -> AppResult<()> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Ok(());
    };

    match command {
        "--help" | "-h" | "help" => {
            ensure_no_extra(&args[1..])?;
            print_help();
        }
        "--version" | "-V" | "version" => {
            ensure_no_extra(&args[1..])?;
            println!("wallpaper-dashboard {}", env!("CARGO_PKG_VERSION"));
        }
        "install-schedule" => {
            let options = parse_schedule_options(&args[1..])?;
            logger.debug(
                "schedule.install.started",
                &format!("interval_minutes={}", options.interval_minutes),
            )?;
            scheduler::install(
                &options.config,
                &options.output,
                options.data.as_deref(),
                options.interval_minutes,
            )?;
            logger.info(
                "schedule.install.completed",
                &format!("interval_minutes={}", options.interval_minutes),
            )?;
            println!(
                "Installed the automatic wallpaper update task (every {} minute(s)).",
                options.interval_minutes
            );
        }
        "remove-schedule" => {
            ensure_no_extra(&args[1..])?;
            logger.debug("schedule.remove.started", "removing automatic update task")?;
            scheduler::remove()?;
            logger.info("schedule.remove.completed", "automatic update task removed")?;
            println!("Removed the automatic wallpaper update task.");
        }
        "schedule-status" => {
            ensure_no_extra(&args[1..])?;
            logger.debug("schedule.status.started", "querying automatic update task")?;
            let status = scheduler::status()?;
            logger.info("schedule.status.completed", "automatic update task queried")?;
            print!("{status}");
        }
        "refresh-data" => {
            let options = parse_data_refresh_options(&args[1..])?;
            logger.debug("data.refresh.started", "refreshing weather and news data")?;
            let report = refresh::refresh(&options.config, &options.output, logger)?;
            logger.info(
                "data.refresh.completed",
                &format!(
                    "weather_days={} news_items={} calendar_events={} output={}",
                    report.weather_days,
                    report.news_items,
                    report
                        .calendar_events
                        .map_or_else(|| "kept".to_owned(), |count| count.to_string()),
                    options.output.display()
                ),
            )?;
            let calendar = match report.calendar_events {
                Some(count) => format!(", {count} calendar event line(s)"),
                None => String::new(),
            };
            println!(
                "Refreshed dashboard data ({} weather day(s), {} headline(s){calendar}) to {}",
                report.weather_days,
                report.news_items,
                options.output.display()
            );
        }
        "install-data-schedule" => {
            let options = parse_data_schedule_options(&args[1..])?;
            logger.debug(
                "data.schedule.install.started",
                &format!(
                    "time={} interval_hours={} output={}",
                    options.at,
                    options.interval_hours,
                    options.output.display()
                ),
            )?;
            scheduler::install_data_refresh(
                &options.config,
                &options.output,
                &options.at,
                options.interval_hours,
            )?;
            logger.info(
                "data.schedule.install.completed",
                &format!(
                    "time={} interval_hours={}",
                    options.at, options.interval_hours
                ),
            )?;
            if options.interval_hours < 24 {
                println!(
                    "Installed the dashboard data refresh task: every {} hour(s), starting daily at {}.",
                    options.interval_hours, options.at
                );
            } else {
                println!(
                    "Installed the daily dashboard data refresh task at {}.",
                    options.at
                );
            }
        }
        "data-schedule-status" => {
            ensure_no_extra(&args[1..])?;
            logger.debug(
                "data.schedule.status.started",
                "querying daily data refresh task",
            )?;
            let status = scheduler::data_refresh_status()?;
            logger.info(
                "data.schedule.status.completed",
                "daily data refresh task queried",
            )?;
            print!("{status}");
        }
        "remove-data-schedule" => {
            ensure_no_extra(&args[1..])?;
            logger.debug(
                "data.schedule.remove.started",
                "removing daily data refresh task",
            )?;
            scheduler::remove_data_refresh()?;
            logger.info(
                "data.schedule.remove.completed",
                "daily data refresh task removed",
            )?;
            println!("Removed the daily dashboard data refresh task.");
        }
        "list-monitors" => {
            ensure_no_extra(&args[1..])?;
            list_monitors(logger)?;
        }
        "compile-layout" => {
            ensure_no_extra(&args[1..])?;
            let source_path = crate::paths::resource(DEFAULT_LAYOUT_SOURCE);
            // The compiled copy goes next to the source it came from.
            let ir_path = source_path.with_file_name(
                Path::new(DEFAULT_LAYOUT_IR)
                    .file_name()
                    .expect("the layout IR name has a file name"),
            );
            logger.debug("layout.compile.started", "compiling XML layout source")?;
            source::compile_file(&source_path, &ir_path)?;
            logger.info(
                "layout.compile.completed",
                &format!("source={} ir={}", source_path.display(), ir_path.display()),
            )?;
            println!(
                "Compiled {} to {}",
                source_path.display(),
                ir_path.display()
            );
        }
        "show-paths" => {
            ensure_no_extra(&args[1..])?;
            show_paths();
        }
        "init" | "render" | "update" => {
            let options = parse_options(&args[1..], command)?;
            match command {
                "init" => {
                    logger.debug(
                        "config.initialize.started",
                        "creating configuration template",
                    )?;
                    initialize(&options.config)?;
                    logger.debug(
                        "config.initialize.completed",
                        "configuration template created",
                    )?;
                }
                "render" => render_command(
                    &options.config,
                    &options.output,
                    options.data.as_deref(),
                    options.layout.as_deref(),
                    logger,
                )?,
                "update" => update_command(&options, logger)?,
                _ => unreachable!(),
            }
        }
        other => {
            return Err(format!("unknown command '{other}'. Run with --help for usage.").into())
        }
    }
    Ok(())
}

/// Renders and applies the wallpaper unless the one on screen already shows
/// the same render model: one image per monitor, or one for all of them.
fn update_command(options: &Options, logger: &mut Logger) -> AppResult<()> {
    let mut inputs = read_render_inputs(&options.config, options.data.as_deref(), None, logger)?;
    if inputs.config.wallpaper_mode == WallpaperMode::Single {
        return update_single(&inputs, &options.output, logger);
    }
    let monitors = DesktopWallpaper::new().and_then(|shell| Ok((shell.monitors()?, shell)));
    match monitors {
        Ok((monitors, shell)) if !monitors.is_empty() => {
            update_each_monitor(&mut inputs, &shell, &monitors, &options.output, logger)
        }
        Ok(_) => {
            logger.info("wallpaper.monitors.none", "fallback=single")?;
            update_single(&inputs, &options.output, logger)
        }
        Err(error) => {
            logger.error(
                "wallpaper.monitors.failed",
                &format!("fallback=single error={error}"),
            )?;
            update_single(&inputs, &options.output, logger)
        }
    }
}

fn update_single(inputs: &RenderInputs, output: &Path, logger: &mut Logger) -> AppResult<()> {
    let fingerprint = update_fingerprint(inputs, None);
    if update_is_current(output, &fingerprint, current_wallpaper_path)? {
        logger.info(
            "wallpaper.update.skipped",
            "render_model_unchanged=true verified_current_wallpaper=true",
        )?;
        println!("Wallpaper is already current; no update was needed.");
        return Ok(());
    }
    render_loaded_inputs(inputs, output, logger)?;
    let wallpaper_path = fs::canonicalize(output)?;
    logger.debug("wallpaper.apply.started", "applying generated wallpaper")?;
    if let Err(error) = set_wallpaper(&wallpaper_path) {
        logger.error("wallpaper.apply.failed", &error.to_string())?;
        return Err(error);
    }
    logger.info(
        "wallpaper.apply.completed",
        &format!("verified_path={}", wallpaper_path.display()),
    )?;
    if let Err(error) = write_update_state(output, &fingerprint) {
        logger.error("wallpaper.state.write.failed", &error.to_string())?;
    }
    println!(
        "Updated desktop wallpaper from {}",
        wallpaper_path.display()
    );
    Ok(())
}

/// Renders each monitor at its own resolution into `<output>-<n>.png` and
/// sets it on that monitor. A monitor that fails keeps its old picture; the
/// others are still updated, and the command then reports the failure.
fn update_each_monitor(
    inputs: &mut RenderInputs,
    shell: &DesktopWallpaper,
    monitors: &[Monitor],
    output: &Path,
    logger: &mut Logger,
) -> AppResult<()> {
    let mut failures = Vec::new();
    let mut updated = 0;
    for (index, monitor) in monitors.iter().enumerate() {
        let number = index + 1;
        let image = monitor_output_path(output, number);
        if !fits_render_limits(monitor.width, monitor.height) {
            let message = format!(
                "monitor={number} size={}x{} exceeds the render limit",
                monitor.width, monitor.height
            );
            logger.error("wallpaper.apply.failed", &message)?;
            failures.push(message);
            continue;
        }
        inputs.config.width = monitor.width;
        inputs.config.height = monitor.height;
        let fingerprint = update_fingerprint(inputs, Some(&monitor.id));
        if update_is_current(&image, &fingerprint, || shell.wallpaper(&monitor.id))? {
            continue;
        }
        let result = render_loaded_inputs(inputs, &image, logger)
            .and_then(|()| Ok(fs::canonicalize(&image)?))
            .and_then(|path| shell.set_wallpaper(&monitor.id, &path));
        match result {
            Ok(applied) => {
                logger.info(
                    "wallpaper.apply.completed",
                    &format!(
                        "monitor={number} size={}x{} verified_path={}",
                        monitor.width,
                        monitor.height,
                        applied.display()
                    ),
                )?;
                if let Err(error) = write_update_state(&image, &fingerprint) {
                    logger.error("wallpaper.state.write.failed", &error.to_string())?;
                }
                updated += 1;
            }
            Err(error) => {
                let message = format!("monitor={number} error={error}");
                logger.error("wallpaper.apply.failed", &message)?;
                failures.push(message);
            }
        }
    }
    if !failures.is_empty() {
        return Err(format!("wallpaper update failed: {}", failures.join("; ")).into());
    }
    if updated == 0 {
        logger.info(
            "wallpaper.update.skipped",
            &format!(
                "render_model_unchanged=true verified_current_wallpaper=true monitors={}",
                monitors.len()
            ),
        )?;
        println!("Wallpaper is already current; no update was needed.");
    } else {
        println!(
            "Updated the wallpaper on {updated} of {} monitor(s).",
            monitors.len()
        );
    }
    Ok(())
}

/// `wallpaper.png` becomes `wallpaper-1.png`, `wallpaper-2.png`, ...
fn monitor_output_path(output: &Path, number: usize) -> PathBuf {
    let stem = output
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "wallpaper".to_owned());
    let name = match output.extension() {
        Some(extension) => format!("{stem}-{number}.{}", extension.to_string_lossy()),
        None => format!("{stem}-{number}"),
    };
    output.with_file_name(name)
}

fn show_paths() {
    let home = crate::paths::home();
    println!("data folder: {} ({})", home.dir.display(), home.reason);
    let data = [
        ("settings", DEFAULT_CONFIG),
        ("data sources", refresh::DEFAULT_CONFIG),
        ("bluetooth devices", crate::devices::DEFAULT_DEVICES_FILE),
        ("wallpaper", DEFAULT_OUTPUT),
        ("dashboard data", refresh::DEFAULT_OUTPUT),
        ("sensor cache", crate::sensors::DEFAULT_CACHE_FILE),
        ("logs", "logs"),
    ];
    for (label, relative) in data {
        println!("  {label}: {}", crate::paths::data(relative).display());
    }
    for (label, relative) in [
        ("layout", DEFAULT_LAYOUT_IR),
        ("layout source", DEFAULT_LAYOUT_SOURCE),
        ("font", crate::platform::system_font::BUNDLED_FONT_FILE),
    ] {
        println!("  {label}: {}", crate::paths::resource(relative).display());
    }
}

fn list_monitors(logger: &mut Logger) -> AppResult<()> {
    let shell = DesktopWallpaper::new()?;
    let monitors = shell.monitors()?;
    logger.info(
        "monitors.list.completed",
        &format!("monitors={}", monitors.len()),
    )?;
    for (index, monitor) in monitors.iter().enumerate() {
        let current = shell
            .wallpaper(&monitor.id)
            .map(|path| path.display().to_string())
            .unwrap_or_else(|error| format!("(unknown: {error})"));
        println!(
            "{}: {}x{}  {}\n   wallpaper: {current}",
            index + 1,
            monitor.width,
            monitor.height,
            monitor.id
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::monitor_output_path;
    use std::path::{Path, PathBuf};

    #[test]
    fn each_monitor_gets_a_numbered_file_next_to_the_output() {
        assert_eq!(
            monitor_output_path(Path::new("out/wallpaper.png"), 2),
            PathBuf::from("out/wallpaper-2.png")
        );
        assert_eq!(
            monitor_output_path(Path::new("image"), 1),
            PathBuf::from("image-1")
        );
    }
}
