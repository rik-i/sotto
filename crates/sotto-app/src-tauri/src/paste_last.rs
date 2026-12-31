use tauri::{AppHandle, Manager};

use crate::platform::paste_transcript;
use crate::tray_state::LastTranscript;
pub fn paste_last_transcript(app: &AppHandle) -> Result<(), String> {
    let text = app
        .state::<LastTranscript>()
        .0
        .lock()
        .expect("last")
        .clone()
        .ok_or_else(|| "no last transcript".to_owned())?;
    let settings_focused = crate::settings_window_focused(app);
    let result = paste_transcript(&text, settings_focused);
    crate::paste_messages::report_paste_result(app, &result);
    Ok(())
}
