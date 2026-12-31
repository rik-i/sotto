#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process;

use sotto_app_lib::launch::LaunchOptions;
use sotto_core::instance::{send_command, AlreadyRunning, InstanceCommand, InstanceServer};

fn main() {
    let mut options = LaunchOptions::parse_from_env();
    if sotto_app_lib::autostart::launched_at_login() {
        options.autostart = true;
    }
    let Some(socket) = sotto_core::instance::socket_path() else {
        eprintln!("sotto: unsupported platform (no app data directory)");
        process::exit(1);
    };

    match InstanceServer::acquire(&socket) {
        Ok(Err(AlreadyRunning)) => {
            let command = options.cold_command.unwrap_or(InstanceCommand::ShowStatus);
            if let Err(err) = send_command(&socket, command) {
                eprintln!("sotto: could not reach running instance: {err}");
                process::exit(1);
            }
        }
        Ok(Ok(server)) => {
            if options.cold_command == Some(InstanceCommand::Cancel) {
                drop(server);
                return;
            }
            sotto_app_lib::run(server, options);
        }
        Err(err) => {
            eprintln!("sotto: could not start instance listener: {err}");
            process::exit(1);
        }
    }
}