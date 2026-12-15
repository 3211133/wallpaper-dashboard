use std::error::Error;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;

const TASK_NAME: &str = "Wallpaper Dashboard Auto Update";
const DATA_REFRESH_TASK_NAME: &str = "Wallpaper Dashboard Daily Data Refresh";

#[cfg(windows)]
pub fn install(
    config: &Path,
    output: &Path,
    data: Option<&Path>,
    interval_minutes: u32,
) -> AppResult<()> {
    use std::fs;
    use std::process::Command;

    if !(1..=1440).contains(&interval_minutes) {
        return Err("--interval-minutes must be between 1 and 1440".into());
    }

    let working_directory = std::env::current_dir()?;
    let executable = std::env::current_exe()?;
    let config = absolute_path(config, &working_directory);
    let output_path = absolute_path(output, &working_directory);
    let data_path = data.map(|path| absolute_path(path, &working_directory));
    let wrapper = working_directory
        .join("tools")
        .join("run-hidden-update.vbs");
    if !wrapper.is_file() {
        return Err(format!(
            "scheduled update wrapper was not found: {}",
            wrapper.display()
        )
        .into());
    }
    let script_host = script_host_executable()?;
    let user_id = current_user_id()?;
    let arguments = hidden_update_arguments(
        &wrapper,
        &executable,
        &working_directory,
        &config,
        &output_path,
        data_path.as_deref(),
    );
    let xml = task_xml(
        &user_id,
        &script_host,
        &arguments,
        &working_directory,
        interval_minutes,
    );
    let xml_path = std::env::temp_dir().join(format!(
        "wallpaper-dashboard-task-{}.xml",
        std::process::id()
    ));
    fs::write(&xml_path, xml)?;

    let result = Command::new("schtasks.exe")
        .args(["/Create", "/TN", TASK_NAME, "/XML"])
        .arg(&xml_path)
        .arg("/F")
        .output();
    let _ = fs::remove_file(&xml_path);
    let result = result?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not register the task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn remove() -> AppResult<()> {
    use std::process::Command;

    let result = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not remove the task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn status() -> AppResult<String> {
    use std::process::Command;

    let result = Command::new("schtasks.exe")
        .args(["/Query", "/TN", TASK_NAME, "/V", "/FO", "LIST"])
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not query the task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    ))
}

#[cfg(windows)]
pub fn install_data_refresh(
    config: &Path,
    output: &Path,
    at: &str,
    interval_hours: u32,
) -> AppResult<()> {
    use std::fs;
    use std::process::Command;

    parse_schedule_time(at)?;
    if !(1..=24).contains(&interval_hours) {
        return Err("--interval-hours must be between 1 and 24".into());
    }
    let working_directory = std::env::current_dir()?;
    let executable = std::env::current_exe()?;
    let config = absolute_path(config, &working_directory);
    let output = absolute_path(output, &working_directory);
    let wrapper = working_directory
        .join("tools")
        .join("run-hidden-data-refresh.vbs");
    if !wrapper.is_file() {
        return Err(format!(
            "daily data refresh wrapper was not found: {}",
            wrapper.display()
        )
        .into());
    }
    let script_host = script_host_executable()?;
    let user_id = current_user_id()?;
    let arguments =
        hidden_data_refresh_arguments(&wrapper, &executable, &working_directory, &config, &output);
    let xml = daily_data_task_xml(
        &user_id,
        &script_host,
        &arguments,
        &working_directory,
        at,
        interval_hours,
    )?;
    let xml_path = std::env::temp_dir().join(format!(
        "wallpaper-dashboard-data-task-{}.xml",
        std::process::id()
    ));
    fs::write(&xml_path, xml)?;
    let result = Command::new("schtasks.exe")
        .args(["/Create", "/TN", DATA_REFRESH_TASK_NAME, "/XML"])
        .arg(&xml_path)
        .arg("/F")
        .output();
    let _ = fs::remove_file(&xml_path);
    let result = result?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not register the daily data task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn remove_data_refresh() -> AppResult<()> {
    use std::process::Command;

    let result = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", DATA_REFRESH_TASK_NAME, "/F"])
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not remove the daily data task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn data_refresh_status() -> AppResult<String> {
    use std::process::Command;

    let result = Command::new("schtasks.exe")
        .args(["/Query", "/TN", DATA_REFRESH_TASK_NAME, "/V", "/FO", "LIST"])
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "Task Scheduler could not query the daily data task ({}): {}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    ))
}

/// Task Scheduler repetition for refreshing more than once a day. The daily
/// trigger restarts the cycle at `--at` each day.
fn data_refresh_repetition(interval_hours: u32) -> String {
    if interval_hours >= 24 {
        return String::new();
    }
    format!(
        "\n      <Repetition>\n        <Interval>PT{interval_hours}H</Interval>\n        <Duration>P1D</Duration>\n        <StopAtDurationEnd>false</StopAtDurationEnd>\n      </Repetition>"
    )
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

#[cfg(windows)]
fn absolute_path(path: &Path, working_directory: &Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        working_directory.join(path)
    }
}

#[cfg(windows)]
fn hidden_update_arguments(
    wrapper: &Path,
    executable: &Path,
    working_directory: &Path,
    config: &Path,
    output: &Path,
    data: Option<&Path>,
) -> String {
    let mut arguments = format!(
        "//B //NoLogo {} {} {} {} {}",
        quoted_path(wrapper),
        quoted_path(executable),
        quoted_path(working_directory),
        quoted_path(config),
        quoted_path(output)
    );
    if let Some(data) = data {
        arguments.push(' ');
        arguments.push_str(&quoted_path(data));
    }
    arguments
}

#[cfg(windows)]
fn hidden_data_refresh_arguments(
    wrapper: &Path,
    executable: &Path,
    working_directory: &Path,
    config: &Path,
    output: &Path,
) -> String {
    format!(
        "//B //NoLogo {} {} {} {} {}",
        quoted_path(wrapper),
        quoted_path(executable),
        quoted_path(working_directory),
        quoted_path(config),
        quoted_path(output)
    )
}

#[cfg(windows)]
fn script_host_executable() -> AppResult<std::path::PathBuf> {
    let windows_directory = std::env::var_os("WINDIR").ok_or("WINDIR is not available")?;
    let executable = std::path::PathBuf::from(windows_directory)
        .join("System32")
        .join("wscript.exe");
    if !executable.is_file() {
        return Err(format!(
            "Windows Script Host was not found: {}",
            executable.display()
        )
        .into());
    }
    Ok(executable)
}

#[cfg(windows)]
fn quoted_path(path: &Path) -> String {
    format!("\"{}\"", path.to_string_lossy())
}

#[cfg(windows)]
fn current_user_id() -> AppResult<String> {
    let username = std::env::var("USERNAME").map_err(|_| "USERNAME is not available")?;
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    if domain.is_empty() {
        Ok(username)
    } else {
        Ok(format!("{domain}\\{username}"))
    }
}

#[cfg(windows)]
fn local_start_boundary(interval_minutes: u32) -> String {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }

    let mut now = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: `now` is a valid writable SYSTEMTIME-compatible structure.
    unsafe { GetLocalTime(&mut now) };
    let total_minutes = u32::from(now.hour) * 60 + u32::from(now.minute) + interval_minutes;
    if total_minutes >= 24 * 60 {
        now.day += 1;
        if now.day > days_in_month(now.year, now.month) {
            now.day = 1;
            now.month += 1;
            if now.month > 12 {
                now.month = 1;
                now.year += 1;
            }
        }
    }
    let minute_of_day = total_minutes % (24 * 60);
    now.hour = (minute_of_day / 60) as u16;
    now.minute = (minute_of_day % 60) as u16;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

#[cfg(windows)]
fn days_in_month(year: u16, month: u16) -> u16 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => 30,
    }
}

#[cfg(windows)]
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

#[cfg(windows)]
fn task_xml(
    user_id: &str,
    executable: &Path,
    arguments: &str,
    working_directory: &Path,
    interval_minutes: u32,
) -> String {
    let user_id = xml_escape(user_id);
    let executable = xml_escape(&executable.to_string_lossy());
    let arguments = xml_escape(arguments);
    let working_directory = xml_escape(&working_directory.to_string_lossy());
    let start_boundary = local_start_boundary(interval_minutes);
    format!(
        r#"<?xml version="1.0" ?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Refresh Wallpaper Dashboard for the signed-in user.</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <Enabled>true</Enabled>
      <StartBoundary>{start_boundary}</StartBoundary>
      <Repetition>
        <Interval>PT{interval_minutes}M</Interval>
        <Duration>P1D</Duration>
        <StopAtDurationEnd>false</StopAtDurationEnd>
      </Repetition>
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
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{executable}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{working_directory}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    )
}

#[cfg(windows)]
fn daily_data_task_xml(
    user_id: &str,
    executable: &Path,
    arguments: &str,
    working_directory: &Path,
    at: &str,
    interval_hours: u32,
) -> AppResult<String> {
    let user_id = xml_escape(user_id);
    let executable = xml_escape(&executable.to_string_lossy());
    let arguments = xml_escape(arguments);
    let working_directory = xml_escape(&working_directory.to_string_lossy());
    let start_boundary = local_daily_start_boundary(at)?;
    let repetition = data_refresh_repetition(interval_hours);
    Ok(format!(
        r#"<?xml version="1.0" ?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Refresh weather and Japanese news for Wallpaper Dashboard.</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <Enabled>true</Enabled>
      <StartBoundary>{start_boundary}</StartBoundary>{repetition}
      <ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>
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
    <RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT10M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{executable}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{working_directory}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    ))
}

#[cfg(windows)]
fn local_daily_start_boundary(at: &str) -> AppResult<String> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }

    let (hour, minute) = parse_schedule_time(at)?;
    let mut now = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: `now` is a valid writable SYSTEMTIME-compatible structure.
    unsafe { GetLocalTime(&mut now) };
    if u32::from(hour) * 60 + u32::from(minute) <= u32::from(now.hour) * 60 + u32::from(now.minute)
    {
        now.day += 1;
        if now.day > days_in_month(now.year, now.month) {
            now.day = 1;
            now.month += 1;
            if now.month > 12 {
                now.month = 1;
                now.year += 1;
            }
        }
    }
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00",
        now.year, now.month, now.day, hour, minute
    ))
}

#[cfg(not(windows))]
pub fn install(
    _config: &Path,
    _output: &Path,
    _data: Option<&Path>,
    _interval_minutes: u32,
) -> AppResult<()> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn remove() -> AppResult<()> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn status() -> AppResult<String> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn install_data_refresh(
    _config: &Path,
    _output: &Path,
    _at: &str,
    _interval_hours: u32,
) -> AppResult<()> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn remove_data_refresh() -> AppResult<()> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(not(windows))]
pub fn data_refresh_status() -> AppResult<String> {
    Err("Task Scheduler registration is supported only on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::{data_refresh_repetition, parse_schedule_time};

    #[test]
    fn data_refresh_repeats_only_when_more_than_daily() {
        assert!(data_refresh_repetition(24).is_empty());
        let hourly = data_refresh_repetition(1);
        assert!(hourly.contains("<Interval>PT1H</Interval>"));
        assert!(hourly.contains("<Duration>P1D</Duration>"));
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
