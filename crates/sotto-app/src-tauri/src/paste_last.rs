use tauri::{AppHandle, Manager};

use crate::platform::paste_transcript;
use crate::tray_state::LastTranscript;
use crate::STATUS_WINDOW;

pub fn paste_last_transcript(app: &AppHandle) -> Result<(), String> {
    let text = app
        .state::<LastTranscript>()
        .0
        .lock()
        .expect("last")
        .clone()
        .ok_or_else(|| "no last transcript".to_owned())?;
    let settings_focused = app
        .webview_windows()
        .values()
        .any(|w| w.label() != STATUS_WINDOW && w.is_focused().unwrap_or(false));
    let result = paste_transcript(&text, settings_focused);
    crate::paste_messages::report_paste_result(app, &result);
    Ok(())
}
