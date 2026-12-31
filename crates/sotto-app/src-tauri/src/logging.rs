use sotto_core::paths;
use tauri::AppHandle;
use tauri_plugin_log::{Target, TargetKind, TimezoneStrategy};
use tauri_plugin_opener::OpenerExt;
use time::macros::format_description;

fn timestamp_format() -> &'static [time::format_description::FormatItem<'static>] {
    format_description!("[[[year]-[month]-[day]][[[hour]:[minute]:[second].[subsecond digits:6]]")
}

pub fn file_plugin_builder() -> tauri_plugin_log::Builder {
    let log_dir = paths::logs_dir().unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&log_dir);
    let timezone = TimezoneStrategy::UseLocal;
    let format_timezone = timezone.clone();
    tauri_plugin_log::Builder::default()
        .level(if cfg!(debug_assertions) {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        })
        .timezone_strategy(timezone)
        .format(move |out, message, record| {
            out.finish(format_args!(
                "[{}][{}][{}] {}",
                format_timezone
                    .get_now()
                    .format(timestamp_format())
                    .unwrap_or_default(),
                record.level(),
                record.target(),
                message
            ))
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_timestamps_carry_microseconds() {
        let text = TimezoneStrategy::UseLocal
            .get_now()
            .format(timestamp_format())
            .unwrap();
        // e.g. [2026-12-31][06:14:02.123456]
        assert!(
            text.len() == "[2026-12-31][06:14:02.123456]".len(),
            "unexpected timestamp: {text}"
        );
        let fraction = text.rsplit('.').next().unwrap();
        assert_eq!(fraction.trim_end_matches(']').len(), 6, "{text}");
    }
}
