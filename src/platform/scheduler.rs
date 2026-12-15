//! Registers the hidden Task Scheduler tasks for the current user.
//!
//! Each task runs a Windows Script Host wrapper from `tools/` that starts the
//! release executable without a console window and returns its exit code.

use crate::calendar::CalendarDate;
use crate::clock::now_local;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type AppResult<T> = Result<T, Box<dyn Error>>;

const WALLPAPER_TASK: TaskKind = TaskKind {
    name: "Wallpaper Dashboard Auto Update",
    label: "automatic wallpaper update task",
    wrapper: "run-hidden-update.vbs",
    description: "Refresh Wallpaper Dashboard for the signed-in user.",
};
const DATA_TASK: TaskKind = TaskKind {
    name: "Wallpaper Dashboard Daily Data Refresh",
    label: "data refresh task",
    wrapper: "run-hidden-data-refresh.vbs",
    description: "Refresh weather and Japanese news for Wallpaper Dashboard.",
};

struct TaskKind {
    name: &'static str,
    label: &'static str,
    wrapper: &'static str,
    description: &'static str,
}

/// When a task starts and how it repeats.
struct Trigger {
    start: String,
    repeat_every: Option<String>,
    needs_network: bool,
    time_limit: &'static str,
}

/// Wallpaper update every `interval_minutes`, first run one interval from now.
pub fn install(
    config: &Path,
    output: &Path,
    data: Option<&Path>,
    interval_minutes: u32,
) -> AppResult<()> {
    if !(1..=1440).contains(&interval_minutes) {
        return Err("--interval-minutes must be between 1 and 1440".into());
    }
    let mut paths = vec![config, output];
    paths.extend(data);
    let now = now_local();
    let minute_of_day = u32::from(now.hour) * 60 + u32::from(now.minute) + interval_minutes;
    let date = today().add_days((minute_of_day / 1440) as i32);
    let minute_of_day = minute_of_day % 1440;
    register(
        &WALLPAPER_TASK,
        &paths,
        Trigger {
            start: start_boundary(date, minute_of_day / 60, minute_of_day % 60),
            repeat_every: Some(format!("PT{interval_minutes}M")),
            needs_network: false,
            time_limit: "PT5M",
        },
    )
}

/// Data refresh daily at `at`, repeated every `interval_hours` below 24.
pub fn install_data_refresh(
    config: &Path,
    output: &Path,
    at: &str,
    interval_hours: u32,
) -> AppResult<()> {
    let (hour, minute) = parse_schedule_time(at)?;
    if !(1..=24).contains(&interval_hours) {
        return Err("--interval-hours must be between 1 and 24".into());
    }
    let now = now_local();
    let already_passed = u32::from(hour) * 60 + u32::from(minute)
        <= u32::from(now.hour) * 60 + u32::from(now.minute);
    let date = today().add_days(i32::from(already_passed));
    register(
        &DATA_TASK,
        &[config, output],
        Trigger {
            start: start_boundary(date, u32::from(hour), u32::from(minute)),
            repeat_every: (interval_hours < 24).then(|| format!("PT{interval_hours}H")),
            needs_network: true,
            time_limit: "PT10M",
        },
    )
}

pub fn remove() -> AppResult<()> {
    run_schtasks(
        &WALLPAPER_TASK,
        "remove",
        &["/Delete", "/TN", WALLPAPER_TASK.name, "/F"],
    )
    .map(|_| ())
}

pub fn status() -> AppResult<String> {
    query(&WALLPAPER_TASK)
}

pub fn remove_data_refresh() -> AppResult<()> {
    run_schtasks(
        &DATA_TASK,
        "remove",
        &["/Delete", "/TN", DATA_TASK.name, "/F"],
    )
    .map(|_| ())
}

pub fn data_refresh_status() -> AppResult<String> {
    query(&DATA_TASK)
}

fn query(task: &TaskKind) -> AppResult<String> {
    let output = run_schtasks(
        task,
        "query",
        &["/Query", "/TN", task.name, "/V", "/FO", "LIST"],
    )?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// Writes the task XML and registers it, replacing an existing task.
/// `paths` are passed to the wrapper after the executable and working folder.
fn register(task: &TaskKind, paths: &[&Path], trigger: Trigger) -> AppResult<()> {
    let working_directory = std::env::current_dir()?;
    let wrapper = working_directory.join("tools").join(task.wrapper);
    if !wrapper.is_file() {
        return Err(format!(
            "{} wrapper was not found: {}",
            task.label,
            wrapper.display()
        )
        .into());
    }
    let windows_directory = std::env::var_os("WINDIR").ok_or("WINDIR is not available")?;
    let script_host = PathBuf::from(windows_directory)
        .join("System32")
        .join("wscript.exe");
    if !script_host.is_file() {
        return Err(format!(
            "Windows Script Host was not found: {}",
            script_host.display()
        )
        .into());
    }

    let mut arguments = vec![
        quoted(&wrapper),
        quoted(&std::env::current_exe()?),
        quoted(&working_directory),
    ];
    arguments.extend(
        paths
            .iter()
            .map(|path| quoted(&working_directory.join(path))),
    );
    let xml = task_xml(
        task,
        &trigger,
        &current_user_id()?,
        &script_host,
        &format!("//B //NoLogo {}", arguments.join(" ")),
        &working_directory,
    );

    let xml_path = std::env::temp_dir().join(format!(
        "wallpaper-dashboard-task-{}.xml",
        std::process::id()
    ));
    fs::write(&xml_path, xml)?;
    let xml_argument = xml_path.to_string_lossy().into_owned();
    let result = run_schtasks(
        task,
        "register",
        &["/Create", "/TN", task.name, "/XML", &xml_argument, "/F"],
    );
    let _ = fs::remove_file(&xml_path);
    result.map(|_| ())
}

fn run_schtasks(task: &TaskKind, action: &str, arguments: &[&str]) -> AppResult<Output> {
    let output = Command::new("schtasks.exe").args(arguments).output()?;
    if !output.status.success() {
        return Err(format!(
            "Task Scheduler could not {action} the {} ({}): {}{}",
            task.label,
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(output)
}

fn task_xml(
    task: &TaskKind,
    trigger: &Trigger,
    user_id: &str,
    command: &Path,
    arguments: &str,
    working_directory: &Path,
) -> String {
    let repetition = trigger
        .repeat_every
        .as_ref()
        .map(|interval| {
            format!(
                "\n      <Repetition>\n        <Interval>{interval}</Interval>\n        \
                 <Duration>P1D</Duration>\n        <StopAtDurationEnd>false</StopAtDurationEnd>\n      \
                 </Repetition>"
            )
        })
        .unwrap_or_default();
    format!(
        r#"<?xml version="1.0" ?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>{description}</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <Enabled>true</Enabled>
      <StartBoundary>{start}</StartBoundary>{repetition}
      <ScheduleByDay>
        <DaysInterval>1</DaysInterval>
      </ScheduleByDay>
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user_id}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>{needs_network}</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>{time_limit}</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{working_directory}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#,
        description = xml_escape(task.description),
        start = trigger.start,
        needs_network = trigger.needs_network,
        time_limit = trigger.time_limit,
        user_id = xml_escape(user_id),
        command = xml_escape(&command.to_string_lossy()),
        arguments = xml_escape(arguments),
        working_directory = xml_escape(&working_directory.to_string_lossy()),
    )
}

fn today() -> CalendarDate {
    let now = now_local();
    CalendarDate {
        year: now.year,
        month: now.month as u8,
        day: now.day as u8,
    }
}

fn start_boundary(date: CalendarDate, hour: u32, minute: u32) -> String {
    format!("{}T{hour:02}:{minute:02}:00", date.iso_label())
}

fn parse_schedule_time(value: &str) -> Result<(u16, u16), String> {
    if value.len() != 5 || value.as_bytes().get(2) != Some(&b':') {
        return Err("--at must use 24-hour HH:MM format".to_owned());
    }
    let hour = value[0..2]
        .parse::<u16>()
        .map_err(|_| "--at must use 24-hour HH:MM format".to_owned())?;
    let minute = value[3..5]
        .parse::<u16>()
        .map_err(|_| "--at must use 24-hour HH:MM format".to_owned())?;
    if hour > 23 || minute > 59 {
        return Err("--at hour must be 00..23 and minute 00..59".to_owned());
    }
    Ok((hour, minute))
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.to_string_lossy())
}

fn current_user_id() -> AppResult<String> {
    let username = std::env::var("USERNAME").map_err(|_| "USERNAME is not available")?;
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => Ok(format!("{domain}\\{username}")),
        _ => Ok(username),
    }
}

fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            character => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{parse_schedule_time, task_xml, Trigger, DATA_TASK};
    use std::path::Path;

    fn xml(repeat_every: Option<&str>) -> String {
        task_xml(
            &DATA_TASK,
            &Trigger {
                start: "2026-12-16T02:00:00".to_owned(),
                repeat_every: repeat_every.map(str::to_owned),
                needs_network: true,
                time_limit: "PT10M",
            },
            "PC\\user",
            Path::new("C:\\Windows\\System32\\wscript.exe"),
            "//B \"a&b\"",
            Path::new("C:\\work"),
        )
    }

    #[test]
    fn task_xml_repeats_only_when_asked_and_escapes_values() {
        assert!(!xml(None).contains("<Repetition>"));
        let hourly = xml(Some("PT1H"));
        assert!(hourly.contains("<Interval>PT1H</Interval>"));
        assert!(hourly.contains("<StartBoundary>2026-12-16T02:00:00</StartBoundary>"));
        assert!(hourly.contains("<RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>"));
        assert!(hourly.contains("//B &quot;a&amp;b&quot;"));
    }

    #[test]
    fn daily_schedule_time_requires_valid_hhmm() {
        assert_eq!(parse_schedule_time("06:00").unwrap(), (6, 0));
        assert_eq!(parse_schedule_time("23:59").unwrap(), (23, 59));
        assert!(parse_schedule_time("6:00").is_err());
        assert!(parse_schedule_time("24:00").is_err());
        assert!(parse_schedule_time("12:60").is_err());
    }
}
