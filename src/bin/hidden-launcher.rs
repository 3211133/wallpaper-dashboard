//! Starts `wallpaper-dashboard.exe` (next to this file) without any window
//! and returns its exit code. Task Scheduler runs this instead of the
//! dashboard so that scheduled runs never flash a console or take focus.
//!
//! Every argument is passed through unchanged, e.g.
//! `hidden-launcher.exe update --config dashboard.ini --output wallpaper.png`.
//! The working folder is the one Task Scheduler starts this in.

#![windows_subsystem = "windows"]

use std::process::{Command, ExitCode};

/// Exit code when the dashboard could not be started at all.
const LAUNCH_FAILED: u8 = 2;

fn main() -> ExitCode {
    let Some(dashboard) = std::env::current_exe()
        .ok()
        .map(|path| path.with_file_name("wallpaper-dashboard.exe"))
    else {
        return ExitCode::from(LAUNCH_FAILED);
    };
    let mut command = Command::new(dashboard);
    command.args(std::env::args_os().skip(1));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // The child gets a console of its own that is never shown, so the
        // programs it starts (curl.exe, schtasks.exe) stay hidden as well.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.status() {
        Ok(status) => match status.code() {
            Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
            None => ExitCode::from(1),
        },
        Err(_) => ExitCode::from(LAUNCH_FAILED),
    }
}
