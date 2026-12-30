use std::sync::atomic::{AtomicBool, Ordering};

use sotto_core::instance::InstanceCommand;

#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub autostart: bool,
    pub cold_command: Option<InstanceCommand>,
}

impl LaunchOptions {
    pub fn parse_from_env() -> LaunchOptions {
        let mut out = LaunchOptions::default();
        for arg in std::env::args().skip(1) {
            match arg.as_str() {
                "--autostart" => out.autostart = true,
                "--toggle" => out.cold_command = Some(InstanceCommand::Toggle),
                "--paste-last" => out.cold_command = Some(InstanceCommand::PasteLast),
                "--cancel" => out.cold_command = Some(InstanceCommand::Cancel),
                _ => {}
            }
        }
        out
    }
}

pub struct ColdStartFlags {
    pub pending_toggle: AtomicBool,
    pub pending_paste_last: AtomicBool,
}

impl ColdStartFlags {
    pub fn from_options(options: &LaunchOptions) -> ColdStartFlags {
        ColdStartFlags {
            pending_toggle: AtomicBool::new(matches!(options.cold_command, Some(InstanceCommand::Toggle))),
            pending_paste_last: AtomicBool::new(matches!(
                options.cold_command,
                Some(InstanceCommand::PasteLast)
            )),
        }
    }

    pub fn take_pending_toggle(&self) -> bool {
        self.pending_toggle.swap(false, Ordering::SeqCst)
    }

    pub fn take_pending_paste_last(&self) -> bool {
        self.pending_paste_last.swap(false, Ordering::SeqCst)
    }
}