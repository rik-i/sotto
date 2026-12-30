//! Where Sotto keeps its files.
//!
//! One place so the dev CLI, the fixture tests, and the app agree on the app data
//! directory and the model directory inside it.

use std::path::PathBuf;

/// Name of the app data directory on every platform.
pub const APP_DIR_NAME: &str = "Sotto";

/// Name of the settings file inside the app data directory.
pub const SETTINGS_FILE: &str = "settings.json";

/// Unix domain socket file for single-instance commands (see [`socket_path`]).
pub const SOCKET_FILE: &str = "instance.sock";

/// Windows port file for single-instance commands (see [`socket_path`]).
#[cfg(windows)]
pub const INSTANCE_PORT_FILE: &str = "instance.port";

/// Marker created after the status window is shown on first launch.
pub const FIRST_LAUNCH_MARKER: &str = ".first-launch-complete";

/// Directory name for log files under the app data directory.
pub const LOGS_DIR_NAME: &str = "logs";

/// The platform's per-user application data directory:
///
/// - macOS: `~/Library/Application Support`
/// - Linux: `$XDG_DATA_HOME` or `~/.local/share`
/// - Windows: `%APPDATA%`
fn data_base() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        None
    }
}

/// Sotto's app data directory (settings, models, logs live under it).
pub fn app_data_dir() -> Option<PathBuf> {
    data_base().map(|b| b.join(APP_DIR_NAME))
}

/// The directory that holds the verified model files.
pub fn models_dir() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join("models"))
}

/// Models directory for the running process: `SOTTO_MODEL_DIR` when set, else [`models_dir`].
pub fn effective_models_dir() -> Option<PathBuf> {
    std::env::var_os("SOTTO_MODEL_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(models_dir)
}

/// The settings file inside the app data directory.
pub fn settings_path() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join(SETTINGS_FILE))
}

/// Socket path for single-instance IPC (`instance.sock` on Unix, port file on Windows).
pub fn socket_path() -> Option<PathBuf> {
    app_data_dir().map(|d| {
        #[cfg(windows)]
        {
            d.join(INSTANCE_PORT_FILE)
        }
        #[cfg(not(windows))]
        {
            d.join(SOCKET_FILE)
        }
    })
}

/// The `logs/` directory inside the app data directory.
pub fn logs_dir() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join(LOGS_DIR_NAME))
}

/// Marker file written after the status window is shown on the very first launch.
pub fn first_launch_marker_path() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join(FIRST_LAUNCH_MARKER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_and_logs_live_under_app_data() {
        let data = app_data_dir().expect("desktop platform");
        let socket = socket_path().expect("socket");
        let logs = logs_dir().expect("logs");
        assert!(socket.starts_with(&data));
        assert!(logs.starts_with(&data));
        assert_eq!(logs.file_name().unwrap(), LOGS_DIR_NAME);
        #[cfg(not(windows))]
        assert_eq!(socket.file_name().unwrap(), SOCKET_FILE);
    }
}
