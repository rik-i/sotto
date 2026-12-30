//! Where Sotto keeps its files.
//!
//! One place so the dev CLI, the fixture tests, and the app agree on the app data
//! directory and the model directory inside it.

use std::path::PathBuf;

/// Name of the app data directory on every platform.
pub const APP_DIR_NAME: &str = "Sotto";

/// Name of the settings file inside the app data directory.
pub const SETTINGS_FILE: &str = "settings.json";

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

/// The settings file inside the app data directory.
pub fn settings_path() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join(SETTINGS_FILE))
}
