mod bluetooth_battery;
mod calendar;
mod cli;
mod clock;
mod config;
mod data;
mod data_provider;
mod data_refresh;
mod layout;
mod layout_ir;
mod layout_source;
mod logging;
mod renderer;
mod rss;
mod scheduler;
mod system_font;
mod weather_icon;
mod wallpaper;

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
            let _ = logger.error("command.failed", &error.to_string());
            eprintln!("error: {error}");
            process::exit(1);
        }
    }
}
