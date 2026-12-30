use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use sotto_core::linux_tools::{run_capture, run_write_stdin, X11ClipboardTool};
use sotto_core::paste::{decide_paste, restore_after_settle, PasteDecision, PASTE_SETTLE_MS};
use sotto_core::postprocess::postprocess;
use sotto_core::settings::Settings;

use super::x11_inject::send_shift_insert;
use crate::paste_types::PasteResult;

pub fn paste_transcript(
    raw_text: &str,
    settings: &Settings,
    settings_window_focused: bool,
) -> PasteResult {
    let Some(tool) = X11ClipboardTool::detect() else {
        let text = postprocess(raw_text, settings);
        if text.is_empty() {
            return PasteResult::Nothing;
        }
        let _ = Clipboard::new().and_then(|mut c| c.set_text(text));
        return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::LinuxNoClipboardTool);
    };
    let text = postprocess(raw_text, settings);
    match decide_paste(&text, settings_window_focused) {
        PasteDecision::SkipEmpty => PasteResult::Nothing,
        PasteDecision::SkipAppFocused { transcript } => {
            if write_text_clipboard(&transcript) {
                PasteResult::SkippedAppFocused
            } else {
                PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite)
            }
        }
        PasteDecision::Execute { transcript } => {
            let snapshot = read_clipboard_text();
            let primary_snapshot = read_primary(&tool);
            if write_text_clipboard(&transcript).is_err() {
                return PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite);
            }
            write_primary(&tool, &transcript);
            let inject_ok = send_shift_insert().unwrap_or(false);
            thread::sleep(Duration::from_millis(PASTE_SETTLE_MS));
            let after = read_clipboard_text().unwrap_or_default();
            let snapshot_taken = snapshot.is_some();
            match restore_after_settle(&transcript, &after, snapshot_taken, inject_ok) {
                sotto_core::paste::RestoreDecision::RestoreSnapshot => {
                    if let Some(prev) = snapshot {
                        let _ = write_text_clipboard(&prev);
                    }
                    if let Some(prev) = primary_snapshot {
                        write_primary(&tool, &prev);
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

fn write_text_clipboard(text: &str) -> Result<(), String> {
    Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_owned()))
        .map_err(|e| e.to_string())
}

fn read_clipboard_text() -> Option<String> {
    Clipboard::new().ok()?.get_text().ok()
}

fn read_primary(tool: &X11ClipboardTool) -> Option<String> {
    match tool {
        X11ClipboardTool::Xclip => run_capture("xclip", &["-selection", "primary", "-o"])
            .ok()
            .and_then(|b| String::from_utf8(b).ok()),
        X11ClipboardTool::Xsel => run_capture("xsel", &["--primary", "-o"])
            .ok()
            .and_then(|b| String::from_utf8(b).ok()),
    }
}

fn write_primary(tool: &X11ClipboardTool, text: &str) -> Result<(), String> {
    match tool {
        X11ClipboardTool::Xclip => {
            run_write_stdin("xclip", &["-selection", "primary"], text)
        }
        X11ClipboardTool::Xsel => run_write_stdin("xsel", &["--primary", "--input"], text),
    }
}