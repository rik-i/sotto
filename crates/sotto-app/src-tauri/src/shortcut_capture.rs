use std::sync::Mutex;

use serde::Serialize;
use sotto_core::settings::SettingsStore;
use sotto_core::shortcut::{Shortcut, ShortcutRole};
use sotto_core::strings;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::hotkey_hub::{probe_combo_registration, DictationActivity, HotkeyHub, HotkeyHubMsg};
use crate::{refresh_all_windows, show_status, ShellState, StatusState, SETTINGS_WINDOW};

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureRole {
    PushToTalk,
    Toggle,
}

impl From<CaptureRole> for ShortcutRole {
    fn from(role: CaptureRole) -> ShortcutRole {
        match role {
            CaptureRole::PushToTalk => ShortcutRole::PushToTalk,
            CaptureRole::Toggle => ShortcutRole::Toggle,
        }
    }
}

pub struct ShortcutCapture(pub Mutex<Option<ShortcutRole>>);

#[derive(Serialize)]
pub struct CaptureStatus {
    active_role: Option<CaptureRole>,
    catalog: std::collections::BTreeMap<String, String>,
}

#[tauri::command]
pub(crate) fn get_capture_status(
    shell: State<'_, Mutex<ShellState>>,
    capture: State<'_, ShortcutCapture>,
) -> CaptureStatus {
    let shell = shell.lock().expect("shell");
    let active = capture.0.lock().expect("capture").map(|r| match r {
        ShortcutRole::PushToTalk => CaptureRole::PushToTalk,
        ShortcutRole::Toggle => CaptureRole::Toggle,
    });
    CaptureStatus {
        active_role: active,
        catalog: strings::catalog(shell.ui_language),
    }
}

#[tauri::command]
pub(crate) fn begin_shortcut_capture(
    app: AppHandle,
    capture: State<'_, ShortcutCapture>,
    role: CaptureRole,
) {
    let role = ShortcutRole::from(role);
    *capture.0.lock().expect("capture") = Some(role);
    app.state::<HotkeyHub>().pause_for_capture();
    let _ = app.emit_to(SETTINGS_WINDOW, "shortcut-capture", ());
}

#[tauri::command]
pub(crate) fn cancel_shortcut_capture(app: AppHandle, capture: State<'_, ShortcutCapture>) {
    *capture.0.lock().expect("capture") = None;
    app.state::<HotkeyHub>().resume_after_capture();
    let _ = app.emit_to(SETTINGS_WINDOW, "shortcut-capture", ());
}

#[tauri::command]
pub(crate) fn finish_shortcut_capture(
    app: AppHandle,
    shell: State<'_, Mutex<ShellState>>,
    capture: State<'_, ShortcutCapture>,
    hub: State<'_, HotkeyHub>,
    role: CaptureRole,
    shortcut: String,
) -> Result<(), String> {
    let expected = *capture.0.lock().expect("capture");
    let role = ShortcutRole::from(role);
    if expected != Some(role) {
        return Err(capture_fail(
            &app,
            &shell,
            hub.inner(),
            "capture not active for this shortcut",
        ));
    }
    *capture.0.lock().expect("capture") = None;

    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();

    let parsed = match Shortcut::parse_for(&shortcut, role) {
        Ok(s) => s,
        Err(err) => {
            return Err(capture_fail(&app, &shell, hub.inner(), &err.to_string()));
        }
    };
    let other = match role {
        ShortcutRole::PushToTalk => &settings.toggle_shortcut,
        ShortcutRole::Toggle => &settings.push_to_talk_shortcut,
    };
    if &parsed == other {
        return Err(capture_fail(
            &app,
            &shell,
            hub.inner(),
            "shortcut equals the other shortcut",
        ));
    }

    if let Err(err) = probe_combo_registration(&parsed) {
        return Err(capture_fail(&app, &shell, hub.inner(), &err));
    }

    match role {
        ShortcutRole::PushToTalk => settings.push_to_talk_shortcut = parsed,
        ShortcutRole::Toggle => settings.toggle_shortcut = parsed,
    }

    let store = SettingsStore::for_app().ok_or_else(|| "settings path unavailable".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;

    hub.resume_after_capture();
    if hub.activity() == DictationActivity::Idle {
        hub.send(HotkeyHubMsg::ApplyShortcuts {
            push_to_talk: settings.push_to_talk_shortcut.clone(),
            toggle: settings.toggle_shortcut.clone(),
        });
    } else {
        hub.queue_shortcuts(settings.push_to_talk_shortcut, settings.toggle_shortcut);
    }

    refresh_all_windows(&app);
    Ok(())
}

fn capture_fail(
    app: &AppHandle,
    shell: &State<'_, Mutex<ShellState>>,
    hub: &HotkeyHub,
    message: &str,
) -> String {
    hub.resume_after_capture();
    show_status(app);
    {
        let mut s = shell.lock().expect("shell");
        s.status = StatusState::Error;
        s.error = Some(message.to_owned());
    }
    if let Some(window) = app.get_webview_window(crate::STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
    message.to_owned()
}