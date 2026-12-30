use sotto_core::paths;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_log::{Target, TargetKind, TimezoneStrategy};

pub fn file_plugin_builder() -> tauri_plugin_log::Builder {
    let log_dir = paths::logs_dir().unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&log_dir);
    tauri_plugin_log::Builder::default()
        .level(if cfg!(debug_assertions) {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        })
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::Folder {
                path: log_dir,
                file_name: Some("sotto".to_string()),
            }),
        ])
}

pub fn log_status_transition(from: Option<crate::StatusState>, to: crate::StatusState) {
    log::info!("status {:?} -> {:?}", from, to);
}

#[tauri::command]
pub fn open_logs_folder(app: AppHandle) -> Result<(), String> {
    let dir = paths::logs_dir().ok_or_else(|| "logs path unavailable".to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}