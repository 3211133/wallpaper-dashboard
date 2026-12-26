use super::{DEFAULT_CONFIG, DEFAULT_LAYOUT_IR, DEFAULT_LAYOUT_SOURCE, DEFAULT_OUTPUT};
use crate::data::refresh;
use crate::paths::HOME_VARIABLE;
use std::error::Error;
use std::path::PathBuf;

type AppResult<T> = Result<T, Box<dyn Error>>;
const DEFAULT_INTERVAL_MINUTES: u32 = 1;

pub(super) struct Options {
    pub(super) config: PathBuf,
    pub(super) output: PathBuf,
    pub(super) data: Option<PathBuf>,
    pub(super) layout: Option<PathBuf>,
}

pub(super) struct ScheduleOptions {
    pub(super) config: PathBuf,
    pub(super) output: PathBuf,
    pub(super) data: Option<PathBuf>,
    pub(super) interval_minutes: u32,
}

pub(super) struct DataRefreshOptions {
    pub(super) config: PathBuf,
    pub(super) output: PathBuf,
}

pub(super) struct DataScheduleOptions {
    pub(super) config: PathBuf,
    pub(super) output: PathBuf,
    pub(super) at: String,
    pub(super) interval_hours: u32,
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

pub(super) fn parse_data_refresh_options(args: &[String]) -> AppResult<DataRefreshOptions> {
    let mut options = DataRefreshOptions {
        config: crate::paths::data(refresh::DEFAULT_CONFIG),
        output: crate::paths::data(refresh::DEFAULT_OUTPUT),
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

pub(super) fn parse_data_schedule_options(args: &[String]) -> AppResult<DataScheduleOptions> {
    let mut options = DataScheduleOptions {
        config: crate::paths::data(refresh::DEFAULT_CONFIG),
        output: crate::paths::data(refresh::DEFAULT_OUTPUT),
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

pub(super) fn parse_schedule_options(args: &[String]) -> AppResult<ScheduleOptions> {
    let mut options = ScheduleOptions {
        config: crate::paths::data(DEFAULT_CONFIG),
        output: crate::paths::data(DEFAULT_OUTPUT),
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

pub(super) fn ensure_no_extra(args: &[String]) -> AppResult<()> {
    if let Some(extra) = args.first() {
        return Err(format!("unexpected argument '{extra}'").into());
    }
    Ok(())
}

pub(super) fn parse_options(args: &[String], command: &str) -> AppResult<Options> {
    let mut options = Options {
        config: crate::paths::data(DEFAULT_CONFIG),
        output: crate::paths::data(DEFAULT_OUTPUT),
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

pub(super) fn print_help() {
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
         wallpaper-dashboard list-monitors\n\
         wallpaper-dashboard show-paths\n\
         wallpaper-dashboard compile-layout\n\
         Defaults: --config {DEFAULT_CONFIG}, --output {DEFAULT_OUTPUT}, both in the data folder\n\
         Data folder: {HOME_VARIABLE} if set, else the first of the current folder, the program's folder\n\
         and %LOCALAPPDATA%\\WallpaperDashboard that has dashboard.ini, else the program's folder for an\n\
         unpacked release, else %LOCALAPPDATA%\\WallpaperDashboard ('show-paths' prints it).\n\
         'compile-layout' compiles {DEFAULT_LAYOUT_SOURCE} into {DEFAULT_LAYOUT_IR}.\n\
         'render' writes a PNG using the compiled layout; --layout previews an uncompiled XML. 'update' changes the Windows desktop wallpaper: one image per monitor (<output>-1.png, ...) unless wallpaper_mode=single.\n\
         'install-schedule' registers periodic updates (default: every minute).\n\
         'refresh-data' fetches daily weather and news into JSON v2.\n\
         'install-data-schedule' registers the hidden data refresh task (default: daily at 06:00; --interval-hours repeats it during the day).\n\
         Logs: logs/wallpaper-dashboard.jsonl in the data folder",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod tests {
    use super::{parse_data_schedule_options, parse_options, parse_schedule_options};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn each_command_accepts_only_its_own_options() {
        assert!(parse_options(&args(&["--layout", "a.xml"]), "render").is_ok());
        assert_eq!(
            parse_options(&args(&["--layout", "a.xml"]), "update")
                .err()
                .unwrap()
                .to_string(),
            "--layout is not available for update"
        );
        assert!(parse_options(&args(&["--output", "a.png"]), "init").is_err());
        assert_eq!(
            parse_options(&args(&["--colour", "red"]), "render")
                .err()
                .unwrap()
                .to_string(),
            "unknown option '--colour'"
        );
    }

    #[test]
    fn flags_need_values_and_debug_needs_none() {
        let options = parse_options(&args(&["--debug", "--data", "d.json"]), "update").unwrap();
        assert_eq!(options.data.unwrap().to_str(), Some("d.json"));
        assert_eq!(
            parse_options(&args(&["--data"]), "update")
                .err()
                .unwrap()
                .to_string(),
            "--data requires a value"
        );
        assert!(parse_options(&args(&["stray"]), "update").is_err());
    }

    #[test]
    fn intervals_stay_inside_their_ranges() {
        for (value, ok) in [
            ("1", true),
            ("1440", true),
            ("0", false),
            ("1441", false),
            ("x", false),
        ] {
            assert_eq!(
                parse_schedule_options(&args(&["--interval-minutes", value])).is_ok(),
                ok,
                "--interval-minutes {value}"
            );
        }
        for (value, ok) in [("1", true), ("24", true), ("0", false), ("25", false)] {
            assert_eq!(
                parse_data_schedule_options(&args(&["--interval-hours", value])).is_ok(),
                ok,
                "--interval-hours {value}"
            );
        }
    }
}
