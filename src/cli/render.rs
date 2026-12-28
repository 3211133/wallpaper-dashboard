use super::DEFAULT_LAYOUT_IR;
use crate::clock::{now_local, LocalDateTime};
use crate::config::{read_config, Config};
use crate::data::{self, CalendarSnapshot};
use crate::layout::compiled;
use crate::logging::Logger;
use crate::render::{render_image, RenderInput, StaticLayerOutcome};
use std::error::Error;
use std::time::Instant;

type AppResult<T> = Result<T, Box<dyn Error>>;

/// Data-folder subfolder for the static layer of each screen size.
const STATIC_CACHE_DIR: &str = "cache";

pub(super) struct RenderInputs {
    pub(super) config: Config,
    pub(super) data: Option<CalendarSnapshot>,
    pub(super) bluetooth_batteries: Vec<crate::platform::bluetooth_battery::BluetoothBattery>,
    pub(super) system_stats: crate::platform::system_stats::SystemStats,
    pub(super) clock: LocalDateTime,
    pub(super) layout: crate::layout::Layout,
    pub(super) layout_fingerprint: String,
    /// Where the static layer of each screen size is kept.
    pub(super) static_cache: Option<std::path::PathBuf>,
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
    let needs = layout.needs();
    let device_rules = if needs.batteries {
        crate::devices::read_rules(&crate::paths::data(crate::devices::DEFAULT_DEVICES_FILE))?
    } else {
        Vec::new()
    };
    let sensors = crate::sensors::read_sensors(
        &device_rules,
        &crate::paths::data(crate::sensors::DEFAULT_CACHE_FILE),
        &needs,
    );
    let bluetooth_batteries = sensors.batteries;
    let system_stats = sensors.stats;
    logger.debug(
        "sensors.read.completed",
        &format!(
            "source={} needs=[{}] devices={} cpu={}% memory={}% disks={} uptime={}s",
            if !needs.sensors() {
                "none"
            } else if sensors.measured {
                "measured"
            } else {
                "cache"
            },
            needs.sensor_key(),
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
        static_cache: Some(crate::paths::data(STATIC_CACHE_DIR)),
    })
}

pub(super) fn render_loaded_inputs(
    inputs: &RenderInputs,
    output_path: &std::path::Path,
    logger: &mut Logger,
) -> AppResult<()> {
    logger.debug("render.started", "rendering PNG")?;
    let started = Instant::now();
    let input = RenderInput {
        config: &inputs.config,
        calendar: inputs.data.as_ref(),
        clock: inputs.clock,
        bluetooth_batteries: &inputs.bluetooth_batteries,
        system_stats: &inputs.system_stats,
        layout: &inputs.layout,
    };
    let report = render_image(&input, inputs.static_cache.as_deref(), output_path)?;
    let static_layer = match &report.static_layer {
        StaticLayerOutcome::Loaded => "loaded".to_owned(),
        StaticLayerOutcome::Created(reason) => format!("created ({reason})"),
        StaticLayerOutcome::NotSaved(reason) => format!("not_saved ({reason})"),
        StaticLayerOutcome::Uncached => "uncached".to_owned(),
    };
    if let StaticLayerOutcome::NotSaved(reason) = &report.static_layer {
        logger.info(
            "render.static_layer.not_saved",
            &format!("the static layer is drawn again next time: {reason}"),
        )?;
    }
    if let Some(reason) = &report.text_not_saved {
        logger.info(
            "render.text_cache.not_saved",
            &format!("text is drawn again next time: {reason}"),
        )?;
    }
    logger.debug(
        "render.completed",
        &format!(
            "elapsed_ms={} static_ms={} dynamic_ms={} write_ms={} static_layer={static_layer} reused_text_and_icons={} drawn_text_and_icons={} width={} height={}",
            started.elapsed().as_millis(),
            report.static_elapsed.as_millis(),
            report.dynamic_elapsed.as_millis(),
            report.write_elapsed.as_millis(),
            report.text_reused,
            report.text_drawn,
            inputs.config.width,
            inputs.config.height
        ),
    )?;
    println!("Rendered {}", output_path.display());
    Ok(())
}
