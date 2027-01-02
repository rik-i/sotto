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
        .max_file_size(2 * 1024 * 1024)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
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

/// One-line startup banner: version, platform, executable and app data paths.
pub fn log_startup_banner() {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    let app_dir = paths::app_data_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "?".to_owned());
    log::info!(
        "sotto {} starting: platform={} profile={} exe={} app_dir={}",
        env!("CARGO_PKG_VERSION"),
        platform_description(),
        if cfg!(debug_assertions) { "debug" } else { "release" },
        exe,
        app_dir,
    );
}

fn platform_description() -> String {
    let base = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    #[cfg(target_os = "windows")]
    return base + &windows_version_suffix();
    #[cfg(not(target_os = "windows"))]
    base
}

#[cfg(target_os = "windows")]
fn windows_version_suffix() -> String {
    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
    }
    let mut info = OsVersionInfoW {
        size: std::mem::size_of::<OsVersionInfoW>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform_id: 0,
        csd: [0; 128],
    };
    let status = unsafe { RtlGetVersion(&mut info) };
    if status == 0 {
        format!(" win={}.{}.{}", info.major, info.minor, info.build)
    } else {
        String::new()
    }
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
