//! Command-line entry point.
//!
//! - `args`: option parsing and help text.
//! - `render`: collects the inputs of one render and draws it.
//! - `update_state`: decides whether the wallpaper on screen is current.

mod args;
mod render;
mod update_state;

use crate::config::initialize;
use crate::data::refresh;
use crate::layout::source;
use crate::logging::Logger;
use crate::platform::scheduler;
use crate::platform::wallpaper::set_wallpaper;
use args::{
    ensure_no_extra, parse_data_refresh_options, parse_data_schedule_options, parse_options,
    parse_schedule_options, print_help, Options,
};
use render::{read_render_inputs, render_command, render_loaded_inputs};
use std::error::Error;
use std::fs;
use std::path::Path;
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
        "compile-layout" => {
            ensure_no_extra(&args[1..])?;
            logger.debug("layout.compile.started", "compiling XML layout source")?;
            source::compile_file(
                Path::new(DEFAULT_LAYOUT_SOURCE),
                Path::new(DEFAULT_LAYOUT_IR),
            )?;
            logger.info(
                "layout.compile.completed",
                &format!("source={DEFAULT_LAYOUT_SOURCE} ir={DEFAULT_LAYOUT_IR}"),
            )?;
            println!("Compiled {DEFAULT_LAYOUT_SOURCE} to {DEFAULT_LAYOUT_IR}");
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
/// the same render model.
fn update_command(options: &Options, logger: &mut Logger) -> AppResult<()> {
    let inputs = read_render_inputs(&options.config, options.data.as_deref(), None, logger)?;
    let fingerprint = update_fingerprint(&inputs);
    if update_is_current(&options.output, &fingerprint)? {
        logger.info(
            "wallpaper.update.skipped",
            "render_model_unchanged=true verified_current_wallpaper=true",
        )?;
        println!("Wallpaper is already current; no update was needed.");
        return Ok(());
    }
    render_loaded_inputs(&inputs, &options.output, logger)?;
    let wallpaper_path = fs::canonicalize(&options.output)?;
    logger.debug("wallpaper.apply.started", "applying generated wallpaper")?;
    if let Err(error) = set_wallpaper(&wallpaper_path) {
        logger.error("wallpaper.apply.failed", &error.to_string())?;
        return Err(error);
    }
    logger.info(
        "wallpaper.apply.completed",
        &format!("verified_path={}", wallpaper_path.display()),
    )?;
    if let Err(error) = write_update_state(&options.output, &fingerprint) {
        logger.error("wallpaper.state.write.failed", &error.to_string())?;
    }
    println!("Updated desktop wallpaper from {}", wallpaper_path.display());
    Ok(())
}
