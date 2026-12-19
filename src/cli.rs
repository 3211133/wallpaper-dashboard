use crate::clock::{now_local, LocalDateTime};
use crate::config::{initialize, read_config, Config};
use crate::data::refresh;
use crate::data::{self, CalendarSnapshot};
use crate::layout::compiled;
use crate::layout::source;
use crate::logging::Logger;
use crate::platform::scheduler;
use crate::platform::wallpaper::{current_wallpaper_path, set_wallpaper};
use crate::render::render_bmp;
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

type AppResult<T> = Result<T, Box<dyn Error>>;
const DEFAULT_CONFIG: &str = "dashboard.ini";
const DEFAULT_OUTPUT: &str = "wallpaper.png";
const DEFAULT_LAYOUT_SOURCE: &str = "layouts/calendar-dashboard.xml";
const DEFAULT_LAYOUT_IR: &str = "layouts/calendar-dashboard.compiled.xml";
const DEFAULT_INTERVAL_MINUTES: u32 = 1;
// Bump this when the same render model can produce different pixels.
const RENDERER_FORMAT_VERSION: &str = "19";
const UPDATE_STATE_FORMAT: &str = "v3";

struct Options {
    config: PathBuf,
    output: PathBuf,
    data: Option<PathBuf>,
    layout: Option<PathBuf>,
}

struct RenderInputs {
    config: Config,
    data: Option<CalendarSnapshot>,
    bluetooth_batteries: Vec<crate::platform::bluetooth_battery::BluetoothBattery>,
    system_stats: crate::platform::system_stats::SystemStats,
    clock: LocalDateTime,
    layout: crate::layout::Layout,
    layout_fingerprint: String,
}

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
                "update" => {
                    let inputs =
                        read_render_inputs(&options.config, options.data.as_deref(), None, logger)?;
                    let fingerprint = update_fingerprint(&inputs);
                    if update_is_current(&options.output, &fingerprint)? {
                        logger.info(
                            "wallpaper.update.skipped",
                            "render_model_unchanged=true verified_current_wallpaper=true",
                        )?;
                        println!("Wallpaper is already current; no update was needed.");
                    } else {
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
                        println!(
                            "Updated desktop wallpaper from {}",
                            wallpaper_path.display()
                        );
                    }
                }
                _ => unreachable!(),
            }
        }
        other => {
            return Err(format!("unknown command '{other}'. Run with --help for usage.").into())
        }
    }
    Ok(())
}

fn update_fingerprint(inputs: &RenderInputs) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    hash_field(
        &mut hash,
        b"package-version",
        env!("CARGO_PKG_VERSION").as_bytes(),
    );
    hash_field(
        &mut hash,
        b"renderer-format",
        RENDERER_FORMAT_VERSION.as_bytes(),
    );
    hash_field(
        &mut hash,
        b"compiled-layout",
        inputs.layout_fingerprint.as_bytes(),
    );
    hash_field(&mut hash, b"width", &inputs.config.width.to_le_bytes());
    hash_field(&mut hash, b"height", &inputs.config.height.to_le_bytes());
    hash_field(&mut hash, b"clock-year", &inputs.clock.year.to_le_bytes());
    hash_field(&mut hash, b"clock-month", &inputs.clock.month.to_le_bytes());
    hash_field(&mut hash, b"clock-day", &inputs.clock.day.to_le_bytes());
    hash_field(&mut hash, b"clock-hour", &inputs.clock.hour.to_le_bytes());
    hash_field(
        &mut hash,
        b"clock-minute",
        &inputs.clock.minute.to_le_bytes(),
    );

    hash_field(
        &mut hash,
        b"bluetooth-battery-count",
        &inputs.bluetooth_batteries.len().to_le_bytes(),
    );
    for battery in &inputs.bluetooth_batteries {
        hash_field(
            &mut hash,
            b"bluetooth-battery-name",
            battery.name.as_bytes(),
        );
        hash_field(&mut hash, b"bluetooth-battery-percent", &[battery.percent]);
        hash_field(
            &mut hash,
            b"bluetooth-battery-kind",
            battery.kind.key().as_bytes(),
        );
    }

    let stats = &inputs.system_stats;
    hash_field(&mut hash, b"system-cpu", &[stats.cpu_percent]);
    hash_field(&mut hash, b"system-memory", &[stats.memory_percent]);
    for disk in &stats.disks {
        hash_field(
            &mut hash,
            b"system-disk",
            format!("{}:{}", disk.letter, disk.free_bytes >> 30).as_bytes(),
        );
    }
    hash_field(
        &mut hash,
        b"system-uptime-minutes",
        &(stats.uptime_seconds / 60).to_le_bytes(),
    );

    match inputs.data.as_ref() {
        Some(calendar) => {
            hash_field(&mut hash, b"data-mode", b"calendar-v2");
            hash_field(&mut hash, b"calendar-stale", &[u8::from(calendar.stale)]);
            hash_field(
                &mut hash,
                b"calendar-day-count",
                &calendar.days.len().to_le_bytes(),
            );
            for (index, day) in calendar.days.iter().enumerate() {
                hash_field(&mut hash, b"calendar-day-index", &index.to_le_bytes());
                hash_field(&mut hash, b"calendar-date", day.date.iso_label().as_bytes());
                hash_optional_field(&mut hash, b"calendar-weather", day.weather.as_deref());
                hash_field(
                    &mut hash,
                    b"calendar-event-count",
                    &day.events.len().to_le_bytes(),
                );
                for (event_index, event) in day.events.iter().enumerate() {
                    hash_field(
                        &mut hash,
                        b"calendar-event-index",
                        &event_index.to_le_bytes(),
                    );
                    hash_field(&mut hash, b"calendar-event", event.as_bytes());
                }
            }
            hash_field(
                &mut hash,
                b"calendar-news-count",
                &calendar.news.len().to_le_bytes(),
            );
            for (index, headline) in calendar.news.iter().enumerate() {
                hash_field(&mut hash, b"calendar-news-index", &index.to_le_bytes());
                hash_field(&mut hash, b"calendar-news", headline.as_bytes());
            }
            hash_optional_field(
                &mut hash,
                b"weather-attribution",
                calendar.weather_attribution.as_deref(),
            );
        }
        None => hash_field(&mut hash, b"data-mode", b"none"),
    }

    format!("{hash:016x}")
}

fn hash_optional_field(hash: &mut u64, label: &[u8], value: Option<&str>) {
    match value {
        Some(value) => {
            hash_field(hash, label, b"some");
            hash_field(hash, label, value.as_bytes());
        }
        None => hash_field(hash, label, b"none"),
    }
}

fn hash_field(hash: &mut u64, label: &[u8], value: &[u8]) {
    for byte in label
        .iter()
        .copied()
        .chain([0])
        .chain(value.iter().copied())
        .chain([0xff])
    {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn update_is_current(output_path: &std::path::Path, fingerprint: &str) -> AppResult<bool> {
    let output_path = match fs::canonicalize(output_path) {
        Ok(path) => path,
        Err(_) => return Ok(false),
    };
    let metadata = match fs::metadata(&output_path) {
        Ok(metadata) => metadata,
        Err(_) => return Ok(false),
    };
    let state = match fs::read_to_string(update_state_path(&output_path)) {
        Ok(state) => state,
        Err(_) => return Ok(false),
    };
    let expected_length = metadata.len().to_string();
    let expected_modified = file_modified_nanos(&metadata).to_string();
    let mut fields = state.lines();
    if fields.next() != Some(UPDATE_STATE_FORMAT)
        || fields.next() != Some(fingerprint)
        || fields.next() != Some(expected_length.as_str())
        || fields.next() != Some(expected_modified.as_str())
    {
        return Ok(false);
    }

    let current_path = match current_wallpaper_path() {
        Ok(path) => path,
        Err(_) => return Ok(false),
    };
    Ok(current_path
        .to_string_lossy()
        .eq_ignore_ascii_case(&output_path.to_string_lossy()))
}

fn write_update_state(output_path: &std::path::Path, fingerprint: &str) -> AppResult<()> {
    let output_path = fs::canonicalize(output_path)?;
    let metadata = fs::metadata(&output_path)?;
    let state = format!(
        "{UPDATE_STATE_FORMAT}\n{fingerprint}\n{}\n{}\n",
        metadata.len(),
        file_modified_nanos(&metadata)
    );
    fs::write(update_state_path(&output_path), state)?;
    Ok(())
}

fn update_state_path(output_path: &std::path::Path) -> std::path::PathBuf {
    let file_name = output_path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| "wallpaper.png".into());
    output_path.with_file_name(format!("{file_name}.state"))
}

fn file_modified_nanos(metadata: &fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}

struct ScheduleOptions {
    config: PathBuf,
    output: PathBuf,
    data: Option<PathBuf>,
    interval_minutes: u32,
}

struct DataRefreshOptions {
    config: PathBuf,
    output: PathBuf,
}

struct DataScheduleOptions {
    config: PathBuf,
    output: PathBuf,
    at: String,
    interval_hours: u32,
}

/// Reads `--flag value` pairs (plus the value-less `--debug`) and hands each
/// pair to `apply`, which rejects flags the command does not accept.
fn parse_flags(
    args: &[String],
    mut apply: impl FnMut(&str, &str) -> AppResult<()>,
) -> AppResult<()> {
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if flag == "-debug" || flag == "--debug" {
            continue;
        }
        if !flag.starts_with("--") {
            return Err(format!("unexpected argument '{flag}'").into());
        }
        let value = args
            .next()
            .ok_or_else(|| format!("{flag} requires a value"))?;
        apply(flag, value)?;
    }
    Ok(())
}

fn unknown_option(flag: &str) -> AppResult<()> {
    Err(format!("unknown option '{flag}'").into())
}

fn whole_number_in(
    value: &str,
    flag: &str,
    range: std::ops::RangeInclusive<u32>,
) -> AppResult<u32> {
    match value.parse::<u32>() {
        Ok(number) if range.contains(&number) => Ok(number),
        _ => Err(format!(
            "{flag} must be a whole number between {} and {}",
            range.start(),
            range.end()
        )
        .into()),
    }
}

fn parse_data_refresh_options(args: &[String]) -> AppResult<DataRefreshOptions> {
    let mut options = DataRefreshOptions {
        config: PathBuf::from(refresh::DEFAULT_CONFIG),
        output: PathBuf::from(refresh::DEFAULT_OUTPUT),
    };
    parse_flags(args, |flag, value| {
        match flag {
            "--config" => options.config = PathBuf::from(value),
            "--output" => options.output = PathBuf::from(value),
            _ => return unknown_option(flag),
        }
        Ok(())
    })?;
    Ok(options)
}

fn parse_data_schedule_options(args: &[String]) -> AppResult<DataScheduleOptions> {
    let mut options = DataScheduleOptions {
        config: PathBuf::from(refresh::DEFAULT_CONFIG),
        output: PathBuf::from(refresh::DEFAULT_OUTPUT),
        at: refresh::DEFAULT_SCHEDULE_TIME.to_owned(),
        interval_hours: 24,
    };
    parse_flags(args, |flag, value| {
        match flag {
            "--config" => options.config = PathBuf::from(value),
            "--output" => options.output = PathBuf::from(value),
            "--at" => options.at = value.to_owned(),
            "--interval-hours" => options.interval_hours = whole_number_in(value, flag, 1..=24)?,
            _ => return unknown_option(flag),
        }
        Ok(())
    })?;
    Ok(options)
}

fn parse_schedule_options(args: &[String]) -> AppResult<ScheduleOptions> {
    let mut options = ScheduleOptions {
        config: PathBuf::from(DEFAULT_CONFIG),
        output: PathBuf::from(DEFAULT_OUTPUT),
        data: None,
        interval_minutes: DEFAULT_INTERVAL_MINUTES,
    };
    parse_flags(args, |flag, value| {
        match flag {
            "--config" => options.config = PathBuf::from(value),
            "--output" => options.output = PathBuf::from(value),
            "--data" => options.data = Some(PathBuf::from(value)),
            "--interval-minutes" => {
                options.interval_minutes = whole_number_in(value, flag, 1..=1440)?
            }
            _ => return unknown_option(flag),
        }
        Ok(())
    })?;
    Ok(options)
}

fn render_command(
    config_path: &std::path::Path,
    output_path: &std::path::Path,
    data_path: Option<&std::path::Path>,
    layout_path: Option<&std::path::Path>,
    logger: &mut Logger,
) -> AppResult<()> {
    let inputs = read_render_inputs(config_path, data_path, layout_path, logger)?;
    render_loaded_inputs(&inputs, output_path, logger)
}

fn read_render_inputs(
    config_path: &std::path::Path,
    data_path: Option<&std::path::Path>,
    layout_path: Option<&std::path::Path>,
    logger: &mut Logger,
) -> AppResult<RenderInputs> {
    let layout_path = layout_path.unwrap_or(Path::new(DEFAULT_LAYOUT_IR));
    logger.debug(
        "layout.read.started",
        &format!("reading layout {}", layout_path.display()),
    )?;
    let (layout, layout_fingerprint) = compiled::read_file(layout_path)?;
    logger.debug(
        "layout.read.completed",
        &format!(
            "version={} fingerprint={layout_fingerprint}",
            compiled::IR_VERSION
        ),
    )?;
    logger.debug("config.read.started", "reading configuration")?;
    let config = read_config(config_path)?;
    logger.debug(
        "config.read.completed",
        &format!("width={} height={}", config.width, config.height),
    )?;

    let data = match data_path {
        Some(data_path) => {
            logger.debug("data.read.started", "reading JSON data")?;
            let data = data::read_file(data_path)?;
            logger.debug(
                "data.read.completed",
                &format!(
                    "calendar_days={} news_items={}",
                    data.days.len(),
                    data.news.len()
                ),
            )?;
            Some(data)
        }
        None => None,
    };
    let device_rules =
        crate::devices::read_rules(std::path::Path::new(crate::devices::DEFAULT_DEVICES_FILE))?;
    let sensors = crate::sensors::read_sensors(
        &device_rules,
        std::path::Path::new(crate::sensors::DEFAULT_CACHE_FILE),
    );
    let bluetooth_batteries = sensors.batteries;
    let system_stats = sensors.stats;
    logger.debug(
        "sensors.read.completed",
        &format!(
            "source={} devices={} cpu={}% memory={}% disks={} uptime={}s",
            if sensors.measured {
                "measured"
            } else {
                "cache"
            },
            bluetooth_batteries
                .iter()
                .map(|battery| format!("{}:{}%", battery.kind.key(), battery.percent))
                .collect::<Vec<_>>()
                .join(","),
            system_stats.cpu_percent,
            system_stats.memory_percent,
            system_stats
                .disks
                .iter()
                .map(|disk| format!("{}:{}GiB", disk.letter, disk.free_bytes >> 30))
                .collect::<Vec<_>>()
                .join(","),
            system_stats.uptime_seconds
        ),
    )?;
    Ok(RenderInputs {
        config,
        data,
        bluetooth_batteries,
        system_stats,
        clock: now_local(),
        layout,
        layout_fingerprint,
    })
}

fn render_loaded_inputs(
    inputs: &RenderInputs,
    output_path: &std::path::Path,
    logger: &mut Logger,
) -> AppResult<()> {
    logger.debug("render.started", "rendering BMP")?;
    let started = Instant::now();
    render_bmp(
        &inputs.config,
        inputs.data.as_ref(),
        inputs.clock,
        &inputs.bluetooth_batteries,
        &inputs.system_stats,
        &inputs.layout,
        output_path,
    )?;
    logger.debug(
        "render.completed",
        &format!(
            "elapsed_ms={} width={} height={}",
            started.elapsed().as_millis(),
            inputs.config.width,
            inputs.config.height
        ),
    )?;
    println!("Rendered {}", output_path.display());
    Ok(())
}

fn ensure_no_extra(args: &[String]) -> AppResult<()> {
    if let Some(extra) = args.first() {
        return Err(format!("unexpected argument '{extra}'").into());
    }
    Ok(())
}

fn parse_options(args: &[String], command: &str) -> AppResult<Options> {
    let mut options = Options {
        config: PathBuf::from(DEFAULT_CONFIG),
        output: PathBuf::from(DEFAULT_OUTPUT),
        data: None,
        layout: None,
    };
    parse_flags(args, |flag, value| {
        let allowed = match flag {
            "--config" => matches!(command, "init" | "render" | "update"),
            "--output" | "--data" => command != "init",
            "--layout" => command == "render",
            _ => return unknown_option(flag),
        };
        if !allowed {
            return Err(format!("{flag} is not available for {command}").into());
        }
        match flag {
            "--config" => options.config = PathBuf::from(value),
            "--output" => options.output = PathBuf::from(value),
            "--data" => options.data = Some(PathBuf::from(value)),
            _ => options.layout = Some(PathBuf::from(value)),
        }
        Ok(())
    })?;
    Ok(options)
}

fn print_help() {
    println!(
        "Wallpaper Dashboard {}\n\
         Usage:\n\
           wallpaper-dashboard --help | --version\n\
           wallpaper-dashboard init [--config <path>] [-debug | --debug]\n\
           wallpaper-dashboard render [--config <path>] [--output <path>] [--data <path>] [--layout <xml>] [-debug | --debug]\n\
           wallpaper-dashboard update [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]\n\
         wallpaper-dashboard install-schedule [--interval-minutes <1..1440>] [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]\n\
         wallpaper-dashboard schedule-status\n\
         wallpaper-dashboard remove-schedule\n\
           wallpaper-dashboard refresh-data [--config <path>] [--output <path>] [-debug | --debug]\n\
           wallpaper-dashboard install-data-schedule [--at <HH:MM>] [--interval-hours <1..24>] [--config <path>] [--output <path>] [-debug | --debug]\n\
           wallpaper-dashboard data-schedule-status\n\
           wallpaper-dashboard remove-data-schedule\n\
         wallpaper-dashboard compile-layout\n\
         Defaults: --config {DEFAULT_CONFIG}, --output {DEFAULT_OUTPUT}\n\
         'compile-layout' compiles {DEFAULT_LAYOUT_SOURCE} into {DEFAULT_LAYOUT_IR}.\n\
         'render' writes a BMP using the compiled layout; --layout previews an uncompiled XML. 'update' changes the Windows desktop wallpaper.\n\
         'install-schedule' registers periodic updates (default: every minute).\n\
         'refresh-data' fetches daily weather and news into JSON v2.\n\
         'install-data-schedule' registers the hidden data refresh task (default: daily at 06:00; --interval-hours repeats it during the day).\n\
         Logs: logs/wallpaper-dashboard.jsonl",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod bluetooth_battery_fingerprint_tests {
    use super::{update_fingerprint, RenderInputs};
    use crate::clock::LocalDateTime;
    use crate::config::read_config;
    use crate::layout::compiled;
    use crate::platform::bluetooth_battery::BluetoothBattery;
    use std::path::Path;

    fn inputs(device_name: &str, percent: u8) -> RenderInputs {
        let config = read_config(Path::new("dashboard.ini")).expect("read config fixture");
        let (layout, layout_fingerprint) =
            compiled::read_file(Path::new("layouts/calendar-dashboard.compiled.xml"))
                .expect("read layout fixture");
        RenderInputs {
            config,
            data: None,
            bluetooth_batteries: vec![BluetoothBattery {
                name: device_name.to_owned(),
                percent,
                kind: crate::devices::DeviceKind::Headphones,
            }],
            system_stats: Default::default(),
            clock: LocalDateTime {
                year: 2026,
                month: 12,
                day: 15,
                hour: 12,
                minute: 0,
            },
            layout,
            layout_fingerprint,
        }
    }

    #[test]
    fn battery_percentage_change_invalidates_update_fingerprint() {
        assert_ne!(
            update_fingerprint(&inputs("ヘッドホン", 75)),
            update_fingerprint(&inputs("ヘッドホン", 76))
        );
    }

    #[test]
    fn battery_device_name_change_invalidates_update_fingerprint() {
        assert_ne!(
            update_fingerprint(&inputs("ヘッドホン", 75)),
            update_fingerprint(&inputs("キーボード", 75))
        );
    }
}
