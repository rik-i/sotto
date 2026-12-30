#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process;

use sotto_core::instance::{send_command, AlreadyRunning, InstanceCommand, InstanceServer};

fn main() {
    let Some(socket) = sotto_core::instance::socket_path() else {
        eprintln!("sotto: unsupported platform (no app data directory)");
        process::exit(1);
    };

    match InstanceServer::acquire(&socket) {
        Ok(Err(AlreadyRunning)) => {
            if let Err(err) = send_command(&socket, InstanceCommand::ShowStatus) {
                eprintln!("sotto: could not reach running instance: {err}");
                process::exit(1);
            }
        }
        Ok(Ok(server)) => sotto_app_lib::run(server),
        Err(err) => {
            eprintln!("sotto: could not start instance listener: {err}");
            process::exit(1);
        }
    }
}