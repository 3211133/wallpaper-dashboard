mod calendar;
mod cli;
mod clock;
mod config;
mod data;
mod devices;
mod layout;
mod logging;
mod paths;
mod platform;
mod render;
mod sensors;

use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().cloned().unwrap_or_else(|| "help".to_owned());
    let debug = args.iter().any(|arg| arg == "-debug" || arg == "--debug");

    let mut logger = match logging::Logger::new(debug, command) {
        Ok(logger) => logger,
        Err(error) => {
            eprintln!("fatal: cannot initialize log output: {error}");
            process::exit(1);
        }
    };

    if let Err(error) = logger.info("command.started", "command started") {
        eprintln!("fatal: cannot write required start log: {error}");
        process::exit(1);
    }

    match cli::run(&args, &mut logger) {
        Ok(()) => {
            if let Err(error) = logger.info("command.completed", "exit_code=0") {
                eprintln!(
                    "fatal: command completed but the required completion log failed: {error}"
                );
                process::exit(1);
            }
        }
        Err(error) => {
            let home = paths::home();
            let _ = logger.error(
                "command.failed",
                &format!("{error} data_folder={}", home.dir.display()),
            );
            eprintln!("error: {error}");
            eprintln!(
                "note: settings, data and logs are in {} ({}); run 'show-paths' to see every path, or set {} to use another folder",
                home.dir.display(),
                home.reason,
                paths::HOME_VARIABLE
            );
            process::exit(1);
        }
    }
}
