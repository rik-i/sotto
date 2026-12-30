use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use sotto_core::paste::{decide_paste, restore_after_settle, PasteDecision, PASTE_SETTLE_MS};
use sotto_core::postprocess::postprocess;
use sotto_core::settings::Settings;

use super::accessibility::{is_trusted, send_cmd_v};

use crate::paste_types::PasteResult;

pub fn paste_transcript(
    raw_text: &str,
    settings: &Settings,
    settings_window_focused: bool,
) -> PasteResult {
    let text = postprocess(raw_text, settings);
    match decide_paste(&text, settings_window_focused) {
        PasteDecision::SkipEmpty => PasteResult::Nothing,
        PasteDecision::SkipAppFocused { transcript } => {
            if write_clipboard(&transcript) {
                PasteResult::SkippedAppFocused
            } else {
                PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite)
            }
        }
        PasteDecision::Execute { transcript } => {
            if !is_trusted(true) {
                let _ = write_clipboard(&transcript);
                return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::Accessibility);
            }
            let mut clipboard = match Clipboard::new() {
                Ok(c) => c,
                Err(_err) => {
                    return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite);
                }
            };
            let snapshot = clipboard.get_text().ok();
            let snapshot_taken = snapshot.is_some();
            if clipboard.set_text(&transcript).is_err() {
                return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite);
            }
            let inject_ok = send_cmd_v();
            thread::sleep(Duration::from_millis(PASTE_SETTLE_MS));
            let after = clipboard.get_text().unwrap_or_default();
            match restore_after_settle(&transcript, &after, snapshot_taken, inject_ok) {
                sotto_core::paste::RestoreDecision::RestoreSnapshot => {
                    if let Some(prev) = snapshot {
                        let _ = clipboard.set_text(&prev);
                    }
                }
                sotto_core::paste::RestoreDecision::LeaveClipboard => {}
            }
            if inject_ok {
                PasteResult::Pasted
            } else {
                PasteResult::LeftOnClipboard
            }
        }
    }
}

fn write_clipboard(text: &str) -> bool {
    Clipboard::new().and_then(|mut c| c.set_text(text.to_owned())).is_ok()
}