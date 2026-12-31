use sotto_core::settings::SettingsStore;
use tauri::AppHandle;
use tauri_plugin_autostart::MacosLauncher;

const AUTOSTART_ARG: &str = "--autostart";

pub fn install_autostart_plugin<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.plugin(tauri_plugin_autostart::init(
        MacosLauncher::LaunchAgent,
        Some(vec![AUTOSTART_ARG]),
    ))
}

pub fn sync_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri_plugin_autostart::ManagerExt;
        let _ = app.autolaunch().disable();
        crate::macos::login_item::set_enabled(enabled)
    }
    #[cfg(not(target_os = "macos"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let autostart = app.autolaunch();
        if enabled {
            autostart.enable().map_err(|e| e.to_string())?;
        } else {
            autostart.disable().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

pub fn sync_autostart_from_settings(app: &AppHandle) {
    let enabled = SettingsStore::for_app()
        .map(|s| s.load().autostart)
        .unwrap_or(false);
    if let Err(err) = sync_autostart(app, enabled) {
        log::warn!("autostart sync: {err}");
    }
}

pub fn launched_at_login() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::macos::login_item::launched_as_login_item()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
