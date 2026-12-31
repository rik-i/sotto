use std::sync::Mutex;

use serde::Serialize;
use sotto_core::settings::SettingsStore;
use sotto_core::shortcut::{Shortcut, ShortcutRole};
use sotto_core::strings;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::hotkey_hub::{probe_combo_registration, DictationActivity, HotkeyHub, HotkeyHubMsg};
use crate::hotkey_main::defer_on_main_loop;
use crate::{refresh_all_windows, ShellState, SETTINGS_WINDOW};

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
    let hub_app = app.clone();
    defer_on_main_loop(&app, move || {
        hub_app.state::<HotkeyHub>().pause_for_capture();
    });
    let _ = app.emit_to(SETTINGS_WINDOW, "shortcut-capture", ());
}

#[tauri::command]
pub(crate) fn cancel_shortcut_capture(app: AppHandle, capture: State<'_, ShortcutCapture>) {
    *capture.0.lock().expect("capture") = None;
    let app2 = app.clone();
    defer_on_main_loop(&app, move || {
        app2.state::<HotkeyHub>().resume_after_capture();
    });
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
        let ui = shell.lock().expect("shell").ui_language;
        return Err(capture_fail(
            &app,
            &shell,
            hub.inner(),
            text_owned(ui, "settings.shortcut.capture_inactive"),
        ));
    }
    *capture.0.lock().expect("capture") = None;

    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();

    let parsed = match Shortcut::parse_for(&shortcut, role) {
        Ok(s) => s,
        Err(_) => {
            let ui = shell.lock().expect("shell").ui_language;
            return Err(capture_fail(
                &app,
                &shell,
                hub.inner(),
                text_owned(ui, "settings.shortcut.invalid"),
            ));
        }
    };
    let other = match role {
        ShortcutRole::PushToTalk => &settings.toggle_shortcut,
        ShortcutRole::Toggle => &settings.push_to_talk_shortcut,
    };
    if &parsed == other {
        let ui = shell.lock().expect("shell").ui_language;
        return Err(capture_fail(
            &app,
            &shell,
            hub.inner(),
            text_owned(ui, "settings.shortcut.equals_other"),
        ));
    }

    if probe_combo_registration(&app, &parsed).is_err() {
        let ui = shell.lock().expect("shell").ui_language;
        return Err(capture_fail(
            &app,
            &shell,
            hub.inner(),
            text_owned(ui, "status.error.shortcut_not_registered"),
        ));
    }

    match role {
        ShortcutRole::PushToTalk => settings.push_to_talk_shortcut = parsed,
        ShortcutRole::Toggle => settings.toggle_shortcut = parsed,
    }

    let store = SettingsStore::for_app().ok_or_else(|| "settings path unavailable".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;

    let ptt = settings.push_to_talk_shortcut.clone();
    let toggle = settings.toggle_shortcut.clone();
    let app2 = app.clone();
    defer_on_main_loop(&app, move || {
        let hub = app2.state::<HotkeyHub>();
        hub.resume_after_capture();
        if hub.activity() == DictationActivity::Idle {
            hub.send(HotkeyHubMsg::ApplyShortcuts {
                push_to_talk: ptt,
                toggle,
            });
        } else {
            hub.queue_shortcuts(ptt, toggle);
        }
        refresh_all_windows(&app2);
    });
    Ok(())
}

fn text_owned(ui: sotto_core::settings::UiLanguage, key: &str) -> String {
    sotto_core::strings::text(ui, key).to_owned()
}

fn capture_fail(
    app: &AppHandle,
    _shell: &State<'_, Mutex<ShellState>>,
    _hub: &HotkeyHub,
    message: impl AsRef<str>,
) -> String {
    let app2 = app.clone();
    defer_on_main_loop(app, move || {
        app2.state::<HotkeyHub>().resume_after_capture();
    });
    let message = message.as_ref().to_owned();
    crate::shell_report::enter_error(app, message.clone(), true);
    message
}