use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sotto_core::language::LanguageMode;
use sotto_core::settings::{Replacement, Settings, SettingsStore, UiLanguage};
use sotto_core::strings::{self, text};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{rebuild_tray, refresh_all_windows, ShellState, SETTINGS_WINDOW};


#[derive(Serialize)]
pub(crate) struct SettingsEditorView {
    catalog: std::collections::BTreeMap<String, String>,
    language: String,
    ui_language: String,
    append_space: bool,
    replacements: Vec<ReplacementRow>,
    push_to_talk_shortcut: String,
    toggle_shortcut: String,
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
    replacements: Vec<ReplacementRow>,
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
        message,
    }
}
