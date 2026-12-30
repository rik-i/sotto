use sotto_core::settings::SettingsStore;
use tauri::{AppHandle, Manager};

use crate::platform::{paste_transcript, PasteResult};
use crate::tray_state::LastTranscript;
use crate::{show_status, ShellState, StatusState, STATUS_WINDOW};

pub fn paste_last_transcript(app: &AppHandle) -> Result<(), String> {
    let text = app
        .state::<LastTranscript>()
        .0
        .lock()
        .expect("last")
        .clone()
        .ok_or_else(|| "no last transcript".to_owned())?;
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let settings_focused = app
        .webview_windows()
        .values()
        .any(|w| w.label() != STATUS_WINDOW && w.is_focused().unwrap_or(false));
    match paste_transcript(&text, &settings, settings_focused) {
        PasteResult::Nothing => {}
        PasteResult::Pasted => {}
        PasteResult::SkippedAppFocused => show_status(app),
        PasteResult::LeftOnClipboard => {
            show_status(app);
        }
        PasteResult::Blocked(reason) => {
            show_status(app);
            let shell = app.state::<std::sync::Mutex<ShellState>>();
            let mut shell = shell.lock().expect("shell");
            shell.status = StatusState::Error;
            shell.error = Some(crate::paste_messages::blocked_message(&reason, shell.ui_language));
        }
    }
    Ok(())
}