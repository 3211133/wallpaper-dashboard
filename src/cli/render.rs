use super::DEFAULT_LAYOUT_IR;
use crate::clock::{now_local, LocalDateTime};
use crate::config::{read_config, Config};
use crate::data::{self, CalendarSnapshot};
use crate::layout::compiled;
use crate::logging::Logger;
use crate::render::render_bmp;
use std::error::Error;
use std::time::Instant;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) struct RenderInputs {
    pub(super) config: Config,
    pub(super) data: Option<CalendarSnapshot>,
    pub(super) bluetooth_batteries: Vec<crate::platform::bluetooth_battery::BluetoothBattery>,
    pub(super) system_stats: crate::platform::system_stats::SystemStats,
    pub(super) clock: LocalDateTime,
    pub(super) layout: crate::layout::Layout,
    pub(super) layout_fingerprint: String,
}

pub(super) fn render_command(
    config_path: &std::path::Path,
    output_path: &std::path::Path,
    data_path: Option<&std::path::Path>,
    layout_path: Option<&std::path::Path>,
    logger: &mut Logger,
) -> AppResult<()> {
    let inputs = read_render_inputs(config_path, data_path, layout_path, logger)?;
    render_loaded_inputs(&inputs, output_path, logger)
}

pub(super) fn read_render_inputs(
    config_path: &std::path::Path,
    data_path: Option<&std::path::Path>,
    layout_path: Option<&std::path::Path>,
    logger: &mut Logger,
) -> AppResult<RenderInputs> {
    let default_layout = crate::paths::resource(DEFAULT_LAYOUT_IR);
    let layout_path = layout_path.unwrap_or(&default_layout);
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
        crate::devices::read_rules(&crate::paths::data(crate::devices::DEFAULT_DEVICES_FILE))?;
    let sensors = crate::sensors::read_sensors(
        &device_rules,
        &crate::paths::data(crate::sensors::DEFAULT_CACHE_FILE),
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

pub(super) fn render_loaded_inputs(
    inputs: &RenderInputs,
    output_path: &std::path::Path,
    logger: &mut Logger,
) -> AppResult<()> {
    logger.debug("render.started", "rendering PNG")?;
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
