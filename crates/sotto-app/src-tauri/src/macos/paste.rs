use std::thread;
use std::time::Duration;

use sotto_core::paste::{decide_paste, restore_after_settle, PasteDecision, PASTE_SETTLE_MS};
use sotto_core::postprocess::postprocess;
use sotto_core::settings::Settings;

use super::accessibility::{is_trusted, send_cmd_v};

use crate::clipboard_snap;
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
            if clipboard_snap::set_text(&transcript) {
                PasteResult::SkippedAppFocused
            } else {
                PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite)
            }
        }
        PasteDecision::Execute { transcript } => {
            if !is_trusted(true) {
                let _ = clipboard_snap::set_text(&transcript);
                return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::Accessibility);
            }
            let snapshot = clipboard_snap::take();
            let snapshot_taken = snapshot.is_some();
            if !clipboard_snap::set_text(&transcript) {
                return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite);
            }
            let inject_ok = send_cmd_v();
            crate::paste_session::begin(transcript.clone(), snapshot.clone(), inject_ok);
            thread::sleep(Duration::from_millis(PASTE_SETTLE_MS));
            let after = clipboard_snap::get_text().unwrap_or_default();
            match restore_after_settle(&transcript, &after, snapshot_taken, inject_ok) {
                sotto_core::paste::RestoreDecision::RestoreSnapshot => {
                    if let Some(prev) = snapshot {
                        let _ = clipboard_snap::restore(&prev);
                    }
                }
                sotto_core::paste::RestoreDecision::LeaveClipboard => {}
            }
            crate::paste_session::finish();
            if inject_ok {
                PasteResult::Pasted
            } else {
                PasteResult::LeftOnClipboard
            }
        }
    }
}
