use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sotto_core::language::{Language, LanguageMode};
use sotto_core::models::ModelManifest;
use sotto_core::recognition::ASR_FILE;
use sotto_core::settings::{Settings, SettingsStore, Theme, UiLanguage};

use crate::audio_devices::{device_fallback_note, list_input_devices};
use sotto_core::strings::{self, text};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{rebuild_tray, refresh_all_windows, ShellState, SETTINGS_WINDOW};


#[derive(Serialize, Clone)]
pub(crate) struct LanguageInfo {
    pub code: String,
    pub installed: bool,
}

/// One language pack file with the languages it serves.
#[derive(Serialize, Clone)]
pub(crate) struct PackInfo {
    pub name: String,
    pub size: u64,
    pub languages: Vec<String>,
    pub installed: bool,
    pub core: bool,
    pub in_use: bool,
    pub downloading: bool,
}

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
    languages: Vec<LanguageInfo>,
    recent_languages: Vec<String>,
    packs: Vec<PackInfo>,
    ui_language: String,
    theme: String,
    append_space: bool,
    sound_feedback: bool,
    overlay_enabled: bool,
    autostart: bool,
    log_transcript: bool,
    push_to_talk_shortcut: String,
    toggle_shortcut: String,
    input_device: Option<String>,
    input_devices: Vec<InputDeviceInfo>,
    input_device_note: Option<String>,
    paste_tools_note: Option<String>,
    accessibility_granted: Option<bool>,
    microphone_granted: Option<bool>,
    message: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SettingsPatch {
    language: String,
    ui_language: String,
    theme: String,
    append_space: bool,
    sound_feedback: bool,
    overlay_enabled: bool,
    autostart: bool,
    log_transcript: bool,
    input_device: Option<String>,
}

#[tauri::command]
pub(crate) fn get_settings_editor(
    app: AppHandle,
    shell: State<'_, Mutex<ShellState>>,
) -> SettingsEditorView {
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let mut shell = shell.lock().expect("shell");
    shell.ui_language = settings.ui_language;
    shell.recognition_language = settings.language;
    build_editor(&app, &settings, None)
}

#[tauri::command]
pub(crate) fn get_strings_catalog(ui_language: String) -> std::collections::BTreeMap<String, String> {
    let ui = UiLanguage::parse(&ui_language).unwrap_or(UiLanguage::DEFAULT);
    strings::catalog(ui)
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
    let prev_language = current.language;
    current.language = LanguageMode::parse(&patch.language).map_err(|e| e.to_string())?;
    if current.language != prev_language
        && let LanguageMode::Fixed(language) = current.language
    {
        current.remember_language(language);
    }
    current.ui_language = UiLanguage::parse(&patch.ui_language)
        .ok_or_else(|| "invalid ui_language".to_owned())?;
    current.theme = Theme::parse(&patch.theme).ok_or_else(|| "invalid theme".to_owned())?;
    current.append_space = patch.append_space;
    current.sound_feedback = patch.sound_feedback;
    current.overlay_enabled = patch.overlay_enabled;
    current.autostart = patch.autostart;
    current.log_transcript = patch.log_transcript;
    current.input_device = patch.input_device.filter(|id| !id.is_empty());
    let store = SettingsStore::for_app().ok_or_else(|| "settings path unavailable".to_owned())?;
    store.save(&current).map_err(|e| e.to_string())?;
    if let Err(err) = crate::autostart::sync_autostart(&app, current.autostart) {
        log::warn!("autostart: {err}");
    }
    {
        let mut shell = shell.lock().expect("shell");
        shell.ui_language = current.ui_language;
        shell.theme = current.theme;
        shell.recognition_language = current.language;
    }
    crate::apply_window_theme(&app, current.theme);
    if prev_ui != current.ui_language {
        crate::apply_window_titles(&app, current.ui_language);
        rebuild_tray(&app, current.ui_language).map_err(|e| e.to_string())?;
    }
    refresh_all_windows(&app);
    crate::tray_menu::sync_tray_from_app(&app);
    Ok(build_editor(
        &app,
        &current,
        Some(text(current.ui_language, "settings.saved").to_owned()),
    ))
}

#[tauri::command]
pub(crate) fn reset_settings(
    app: AppHandle,
    shell: State<'_, Mutex<ShellState>>,
) -> Result<SettingsEditorView, String> {
    let defaults = Settings::default().repaired_for_platform();
    let store = SettingsStore::for_app().ok_or_else(|| "settings path unavailable".to_owned())?;
    store.save(&defaults).map_err(|e| e.to_string())?;
    if let Err(err) = crate::autostart::sync_autostart(&app, defaults.autostart) {
        log::warn!("autostart: {err}");
    }
    {
        let mut shell = shell.lock().expect("shell");
        shell.ui_language = defaults.ui_language;
        shell.theme = defaults.theme;
        shell.recognition_language = defaults.language;
    }
    crate::apply_window_titles(&app, defaults.ui_language);
    crate::apply_window_theme(&app, defaults.theme);
    rebuild_tray(&app, defaults.ui_language).map_err(|e| e.to_string())?;
    refresh_all_windows(&app);
    Ok(build_editor(
        &app,
        &defaults,
        Some(text(defaults.ui_language, "settings.saved").to_owned()),
    ))
}

pub(crate) fn open_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW) else {
        return;
    };
    let ui = app
        .state::<Mutex<ShellState>>()
        .lock()
        .map(|shell| shell.ui_language)
        .unwrap_or(sotto_core::settings::UiLanguage::DEFAULT);
    crate::apply_window_titles(app, ui);
    let theme = app
        .state::<Mutex<ShellState>>()
        .lock()
        .map(|shell| shell.theme)
        .unwrap_or(sotto_core::settings::Theme::DEFAULT);
    crate::apply_window_theme(app, theme);
    let _ = window.show();
    let _ = window.set_focus();
    #[cfg(target_os = "macos")]
    let _ = crate::macos::microphone::prepare_for_input_capture(app);
    let _ = window.emit("settings-refresh", ());
    let _ = try_start_level_meter(app, None);
}

fn pack_infos(app: &AppHandle, settings: &Settings, installed: &[&'static str]) -> Vec<PackInfo> {
    let manifest = ModelManifest::embedded();
    let downloading = crate::language_packs::downloading_packs(app);
    let current_pack = match settings.language {
        LanguageMode::Fixed(language) => Some(language.pack()),
        LanguageMode::Auto => None,
    };
    let mut packs: Vec<PackInfo> = Vec::new();
    for language in Language::ALL {
        let pack = language.pack();
        if let Some(existing) = packs.iter_mut().find(|p| p.name == pack) {
            existing.languages.push(language.code().to_owned());
            continue;
        }
        let size = manifest.entry(pack).map(|entry| entry.size).unwrap_or(0);
        packs.push(PackInfo {
            name: pack.to_owned(),
            size,
            languages: vec![language.code().to_owned()],
            installed: installed.contains(&pack),
            core: pack == ASR_FILE,
            in_use: current_pack == Some(pack),
            downloading: downloading.contains(&pack),
        });
    }
    packs
}

fn build_editor(app: &AppHandle, settings: &Settings, message: Option<String>) -> SettingsEditorView {
    let lang = settings.ui_language;
    let installed = crate::language_packs::installed_pack_names();
    let packs = pack_infos(app, settings, &installed);
    SettingsEditorView {
        catalog: strings::catalog(lang),
        language: settings.language.to_string(),
        languages: Language::ALL
            .iter()
            .map(|l| LanguageInfo {
                code: l.code().to_owned(),
                installed: installed.contains(&l.pack()),
            })
            .collect(),
        recent_languages: settings.recent_languages.clone(),
        packs,
        ui_language: settings.ui_language.code().to_owned(),
        theme: settings.theme.code().to_owned(),
        append_space: settings.append_space,
        sound_feedback: settings.sound_feedback,
        overlay_enabled: settings.overlay_enabled,
        autostart: settings.autostart,
        log_transcript: settings.log_transcript,
        push_to_talk_shortcut: settings.push_to_talk_shortcut.to_string(),
        toggle_shortcut: settings.toggle_shortcut.to_string(),
        input_device: settings.input_device.clone(),
        input_devices: list_input_devices()
            .into_iter()
            .map(|d| InputDeviceInfo {
                id: d.id,
                name: d.name,
                is_default: d.is_default,
            })
            .collect(),
        input_device_note: device_fallback_note(settings, lang),
        paste_tools_note: paste_tools_note(lang),
        accessibility_granted: accessibility_granted(),
        microphone_granted: microphone_granted(),
        message,
    }
}

pub(crate) fn try_start_level_meter(app: &AppHandle, input_device: Option<String>) -> Result<(), String> {
    if !settings_window_shown(app) {
        log::debug!("level meter: skipped (settings window hidden)");
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    if !crate::macos::microphone::may_open_input_stream() {
        log::debug!("level meter: skipped (microphone not authorized)");
        return Ok(());
    }
    let slot = app.state::<crate::audio_devices::LevelMeterSlot>();
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    if let Some(id) = input_device.filter(|s| !s.is_empty()) {
        settings.input_device = Some(id);
    }
    let device = crate::audio_devices::resolve_input_device(&settings)?;
    let meter = crate::audio_devices::start_level_meter(app.clone(), device)?;
    let mut guard = slot.0.lock().expect("level meter");
    if let Some(old) = guard.take() {
        drop(old);
    }
    *guard = Some(meter);
    Ok(())
}

fn settings_window_shown(app: &AppHandle) -> bool {
    app.get_webview_window(SETTINGS_WINDOW)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

#[tauri::command]
pub(crate) fn start_input_level_meter(
    app: AppHandle,
    input_device: Option<String>,
) -> Result<(), String> {
    try_start_level_meter(&app, input_device)
}

#[tauri::command]
pub(crate) fn stop_input_level_meter(
    slot: State<'_, crate::audio_devices::LevelMeterSlot>,
) {
    if let Some(mut meter) = slot.0.lock().expect("level meter").take() {
        meter.stop();
    }
}

fn accessibility_granted() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        Some(crate::macos::accessibility::is_trusted(false))
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn microphone_granted() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::microphone::is_granted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// First-run setup hint: which external tool is missing for pasting on this session.
fn paste_tools_note(lang: UiLanguage) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        use sotto_core::linux_tools::{WaylandPasteTool, X11ClipboardTool};
        if crate::linux::session::is_wayland() {
            if WaylandPasteTool::ordered_chain().is_empty() {
                return Some(text(lang, "settings.paste_tools.wayland").to_owned());
            }
        } else if crate::linux::session::is_x11() && X11ClipboardTool::detect().is_none() {
            return Some(text(lang, "settings.paste_tools.x11").to_owned());
        }
    }
    let _ = lang;
    None
}
