use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sotto_core::language::LanguageMode;
use sotto_core::settings::{Replacement, Settings, SettingsStore, UiLanguage};

#[cfg(target_os = "macos")]
use crate::audio_devices::{device_fallback_note, list_input_devices};
use sotto_core::strings::{self, text};
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub(crate) fn start_input_level_meter(_input_device: Option<String>) -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub(crate) fn stop_input_level_meter() {}

use crate::{rebuild_tray, refresh_all_windows, ShellState, SETTINGS_WINDOW};


#[derive(Serialize, Clone)]
pub(crate) struct InputDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Serialize)]
pub(crate) struct SettingsEditorView {
    catalog: std::collections::BTreeMap<String, String>,
    language: String,
    ui_language: String,
    append_space: bool,
    sound_feedback: bool,
    overlay_enabled: bool,
    autostart: bool,
    replacements: Vec<ReplacementRow>,
    push_to_talk_shortcut: String,
    toggle_shortcut: String,
    input_device: Option<String>,
    input_devices: Vec<InputDeviceInfo>,
    input_device_note: Option<String>,
    message: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ReplacementRow {
    from: String,
    to: String,
}

#[derive(Deserialize)]
pub(crate) struct SettingsPatch {
    language: String,
    ui_language: String,
    append_space: bool,
    sound_feedback: bool,
    overlay_enabled: bool,
    autostart: bool,
    replacements: Vec<ReplacementRow>,
    input_device: Option<String>,
}

#[tauri::command]
pub(crate) fn get_settings_editor(shell: State<'_, Mutex<ShellState>>) -> SettingsEditorView {
    let shell = shell.lock().expect("shell");
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    build_editor(&shell, &settings, None)
}

#[tauri::command]
pub(crate) fn save_settings(
    app: AppHandle,
    shell: State<'_, Mutex<ShellState>>,
    patch: SettingsPatch,
) -> Result<SettingsEditorView, String> {
    let mut current = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let prev_ui = current.ui_language;
    current.language = LanguageMode::parse(&patch.language).map_err(|e| e.to_string())?;
    current.ui_language = UiLanguage::parse(&patch.ui_language)
        .ok_or_else(|| "invalid ui_language".to_owned())?;
    current.append_space = patch.append_space;
    current.sound_feedback = patch.sound_feedback;
    current.overlay_enabled = patch.overlay_enabled;
    current.autostart = patch.autostart;
    current.input_device = patch.input_device.filter(|id| !id.is_empty());
    current.replacements = patch
        .replacements
        .into_iter()
        .map(|r| Replacement {
            from: r.from,
            to: r.to,
        })
        .collect();
    let store = SettingsStore::for_app().ok_or_else(|| "settings path unavailable".to_owned())?;
    store.save(&current).map_err(|e| e.to_string())?;
    if let Err(err) = crate::autostart::sync_autostart(&app, current.autostart) {
        log::warn!("autostart: {err}");
    }
    {
        let mut shell = shell.lock().expect("shell");
        shell.ui_language = current.ui_language;
        shell.recognition_language = current.language;
    }
    if prev_ui != current.ui_language {
        rebuild_tray(&app, current.ui_language).map_err(|e| e.to_string())?;
    }
    refresh_all_windows(&app);
    let shell = shell.lock().expect("shell");
    Ok(build_editor(
        &shell,
        &current,
        Some(text(current.ui_language, "settings.saved").to_owned()),
    ))
}

pub(crate) fn open_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW) else {
        return;
    };
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("settings-refresh", ());
}

fn build_editor(shell: &ShellState, settings: &Settings, message: Option<String>) -> SettingsEditorView {
    let lang = shell.ui_language;
    SettingsEditorView {
        catalog: strings::catalog(lang),
        language: settings.language.to_string(),
        ui_language: settings.ui_language.code().to_owned(),
        append_space: settings.append_space,
        sound_feedback: settings.sound_feedback,
        overlay_enabled: settings.overlay_enabled,
        autostart: settings.autostart,
        replacements: settings
            .replacements
            .iter()
            .map(|r| ReplacementRow {
                from: r.from.clone(),
                to: r.to.clone(),
            })
            .collect(),
        push_to_talk_shortcut: settings.push_to_talk_shortcut.to_string(),
        toggle_shortcut: settings.toggle_shortcut.to_string(),
        input_device: settings.input_device.clone(),
        input_devices: {
            #[cfg(target_os = "macos")]
            {
                list_input_devices()
                    .into_iter()
                    .map(|d| InputDeviceInfo {
                        id: d.id,
                        name: d.name,
                        is_default: d.is_default,
                    })
                    .collect()
            }
            #[cfg(not(target_os = "macos"))]
            {
                Vec::new()
            }
        },
        #[cfg(target_os = "macos")]
        input_device_note: device_fallback_note(settings),
        #[cfg(not(target_os = "macos"))]
        input_device_note: None,
        message,
    }
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) fn start_input_level_meter(
    app: AppHandle,
    slot: State<'_, crate::audio_devices::LevelMeterSlot>,
    input_device: Option<String>,
) -> Result<(), String> {
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    if let Some(id) = input_device.filter(|s| !s.is_empty()) {
        settings.input_device = Some(id);
    }
    let device = crate::audio_devices::resolve_input_device(&settings)?;
    let meter = crate::audio_devices::start_level_meter(app, device)?;
    let mut guard = slot.0.lock().expect("level meter");
    if let Some(old) = guard.take() {
        drop(old);
    }
    *guard = Some(meter);
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) fn stop_input_level_meter(
    slot: State<'_, crate::audio_devices::LevelMeterSlot>,
) {
    if let Some(mut meter) = slot.0.lock().expect("level meter").take() {
        meter.stop();
    }
}
