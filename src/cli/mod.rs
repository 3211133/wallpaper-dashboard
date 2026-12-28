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
use crate::layout::{compiled, source};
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
            // Only the sources the layout shows are fetched. A layout that
            // cannot be read must not stop the data: fetch every source on.
            let layout_path = crate::paths::resource(DEFAULT_LAYOUT_IR);
            let needs = match compiled::read_file(&layout_path) {
                Ok((layout, _)) => Some(layout.needs()),
                Err(error) => {
                    logger.info(
                        "data.refresh.layout_unread",
                        &format!("fetching every source that is on: {error}"),
                    )?;
                    None
                }
            };
            let report =
                refresh::refresh(&options.config, &options.output, needs.as_ref(), logger)?;
            // A successful run read every source that is on, so a missing
            // count is a source turned off.
            let count =
                |value: Option<usize>| value.map_or_else(|| "off".to_owned(), |n| n.to_string());
            logger.info(
                "data.refresh.completed",
                &format!(
                    "weather_days={} news_items={} calendar_events={} output={}",
                    count(report.weather_days),
                    count(report.news_items),
                    count(report.calendar_events),
                    options.output.display()
                ),
            )?;
            let parts = [
                report
                    .weather_days
                    .map(|days| format!("{days} weather day(s)")),
                report
                    .news_items
                    .map(|items| format!("{items} headline(s)")),
                report
                    .calendar_events
                    .map(|lines| format!("{lines} calendar event line(s)")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
            let summary = if parts.is_empty() {
                "nothing to fetch: no source that is on is in the layout".to_owned()
            } else {
                parts.join(", ")
            };
            println!(
                "Refreshed dashboard data ({summary}) to {}",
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
            // Always the data folder: render looks there first, so a copy
            // written anywhere else could be shadowed by an older one.
            let ir_path = crate::paths::data(DEFAULT_LAYOUT_IR);
            if let Some(parent) = ir_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
            }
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
            update_each_monitor(&mut inputs, &shell, &monitors, &options.output, logger).map(|_| ())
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

/// The two per-monitor calls `update` makes, so tests can stand in for
/// the shell.
trait MonitorWallpapers {
    fn wallpaper(&self, monitor_id: &str) -> AppResult<PathBuf>;
    fn set_wallpaper(&self, monitor_id: &str, image: &Path) -> AppResult<PathBuf>;
}

impl MonitorWallpapers for DesktopWallpaper {
    fn wallpaper(&self, monitor_id: &str) -> AppResult<PathBuf> {
        DesktopWallpaper::wallpaper(self, monitor_id)
    }
    fn set_wallpaper(&self, monitor_id: &str, image: &Path) -> AppResult<PathBuf> {
        DesktopWallpaper::set_wallpaper(self, monitor_id, image)
    }
}

/// Renders each monitor at its own resolution into `<output>-<n>.png` and
/// sets it on that monitor. A monitor that fails keeps its old picture; the
/// others are still updated, and the command then reports the failure.
/// Returns how many monitors got a new picture.
fn update_each_monitor(
    inputs: &mut RenderInputs,
    shell: &impl MonitorWallpapers,
    monitors: &[Monitor],
    output: &Path,
    logger: &mut Logger,
) -> AppResult<usize> {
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
    Ok(updated)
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
    use super::{monitor_output_path, update_each_monitor, MonitorWallpapers};
    use super::{AppResult, Monitor, RenderInputs};
    use crate::clock::LocalDateTime;
    use crate::config::read_config;
    use crate::layout::compiled;
    use crate::logging::Logger;
    use crate::platform::wallpaper::plain_path;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    /// Remembers one wallpaper per monitor; `failing` monitors refuse.
    #[derive(Default)]
    struct FakeShell {
        current: RefCell<HashMap<String, PathBuf>>,
        failing: Vec<String>,
    }

    impl MonitorWallpapers for FakeShell {
        fn wallpaper(&self, monitor_id: &str) -> AppResult<PathBuf> {
            self.current
                .borrow()
                .get(monitor_id)
                .cloned()
                .ok_or_else(|| "no wallpaper".into())
        }
        fn set_wallpaper(&self, monitor_id: &str, image: &Path) -> AppResult<PathBuf> {
            if self.failing.iter().any(|id| id == monitor_id) {
                return Err("refused".into());
            }
            let image = plain_path(image);
            self.current
                .borrow_mut()
                .insert(monitor_id.to_owned(), image.clone());
            Ok(image)
        }
    }

    struct Scratch {
        directory: PathBuf,
        logger: Logger,
        inputs: RenderInputs,
    }

    impl Scratch {
        fn new(label: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "wallpaper-dashboard-monitors-{label}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir_all(&directory).unwrap();
            let (layout, layout_fingerprint) =
                compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml")).unwrap();
            Self {
                logger: Logger::to_file(directory.join("test.jsonl")),
                inputs: RenderInputs {
                    config: read_config(Path::new("dashboard.ini")).unwrap(),
                    data: None,
                    bluetooth_batteries: Vec::new(),
                    system_stats: Default::default(),
                    clock: LocalDateTime {
                        year: 2026,
                        month: 12,
                        day: 21,
                        hour: 8,
                        minute: 0,
                    },
                    layout,
                    layout_fingerprint,
                    static_cache: Some(directory.join("cache")),
                },
                directory,
            }
        }

        fn run(&mut self, shell: &FakeShell, monitors: &[Monitor]) -> AppResult<usize> {
            let output = self.directory.join("wallpaper.png");
            update_each_monitor(&mut self.inputs, shell, monitors, &output, &mut self.logger)
        }

        fn image(&self, number: usize) -> PathBuf {
            self.directory.join(format!("wallpaper-{number}.png"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }

    fn monitor(id: &str, width: u32, height: u32) -> Monitor {
        Monitor {
            id: id.to_owned(),
            width,
            height,
        }
    }

    #[test]
    fn each_monitor_is_set_once_then_skipped_while_current() {
        let mut scratch = Scratch::new("skip");
        let shell = FakeShell::default();
        let monitors = [monitor("a", 640, 360), monitor("b", 960, 540)];
        assert_eq!(scratch.run(&shell, &monitors).unwrap(), 2);
        let png = std::fs::read(scratch.image(2)).unwrap();
        // PNG IHDR: width and height, big-endian, at bytes 16..24.
        assert_eq!(&png[16..24], &[0, 0, 3, 192, 0, 0, 2, 28]);
        assert_eq!(scratch.run(&shell, &monitors).unwrap(), 0);
        // Someone else changed monitor b's wallpaper: only b is redone.
        shell
            .current
            .borrow_mut()
            .insert("b".to_owned(), PathBuf::from("C:/other.png"));
        assert_eq!(scratch.run(&shell, &monitors).unwrap(), 1);
    }

    #[test]
    fn a_failing_monitor_keeps_its_picture_and_the_others_update() {
        let mut scratch = Scratch::new("fail");
        let shell = FakeShell {
            failing: vec!["a".to_owned()],
            ..FakeShell::default()
        };
        shell
            .current
            .borrow_mut()
            .insert("a".to_owned(), PathBuf::from("C:/old.png"));
        let error = scratch
            .run(&shell, &[monitor("a", 640, 360), monitor("b", 640, 360)])
            .unwrap_err()
            .to_string();
        assert!(error.contains("monitor=1"), "{error}");
        assert_eq!(shell.wallpaper("a").unwrap(), PathBuf::from("C:/old.png"));
        assert!(shell.wallpaper("b").is_ok());
        assert!(!scratch.directory.join("wallpaper-1.png.state").exists());
        assert!(scratch.directory.join("wallpaper-2.png.state").exists());
    }

    #[test]
    fn swapped_or_oversized_monitors_are_handled() {
        let mut scratch = Scratch::new("order");
        let shell = FakeShell::default();
        let (a, b) = (monitor("a", 640, 360), monitor("b", 640, 360));
        assert_eq!(scratch.run(&shell, &[a.clone(), b.clone()]).unwrap(), 2);
        // The numbered files now belong to the other monitor: both redone.
        assert_eq!(scratch.run(&shell, &[b, a.clone()]).unwrap(), 2);
        let error = scratch
            .run(&shell, &[monitor("huge", 20_000, 360), a])
            .unwrap_err()
            .to_string();
        assert!(error.contains("exceeds the render limit"), "{error}");
    }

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
