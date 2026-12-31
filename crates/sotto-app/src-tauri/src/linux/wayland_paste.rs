use std::process::Command;
use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use sotto_core::linux_tools::{run_write_stdin, WaylandPasteTool};
use sotto_core::paste::{decide_paste, restore_after_settle, PasteDecision, PASTE_SETTLE_MS};
use sotto_core::postprocess::postprocess;
use sotto_core::settings::Settings;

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
            if Clipboard::new().and_then(|mut c| c.set_text(transcript)).is_ok() {
                PasteResult::SkippedAppFocused
            } else {
                PasteResult::Blocked(crate::paste_types::PasteBlockedReason::ClipboardWrite)
            }
        }
        PasteDecision::Execute { transcript } => {
            for tool in WaylandPasteTool::ordered_chain() {
                if let Ok(result) = try_tool(tool, &transcript)
                    && matches!(result, PasteResult::Pasted | PasteResult::LeftOnClipboard)
                {
                    return result;
                }
            }
            let _ = Clipboard::new().and_then(|mut c| c.set_text(transcript.clone()));
            PasteResult::Blocked(crate::paste_types::PasteBlockedReason::WaylandNoPasteTools)
        }
    }
}

fn try_tool(tool: WaylandPasteTool, transcript: &str) -> Result<PasteResult, String> {
    match tool {
        WaylandPasteTool::Wtype => type_direct("wtype", transcript),
        WaylandPasteTool::Ydotool => type_ydotool(transcript),
        WaylandPasteTool::WlClipboard => wl_copy_ctrl_v(transcript),
    }
}

fn type_ydotool(transcript: &str) -> Result<PasteResult, String> {
    let status = Command::new("ydotool")
        .args(["type", "--", transcript])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(PasteResult::Pasted)
    } else {
        Err("ydotool failed".to_owned())
    }
}

fn type_direct(cmd: &str, arg: &str) -> Result<PasteResult, String> {
    let status = Command::new(cmd)
        .arg(arg)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(PasteResult::Pasted)
    } else {
        Err(format!("{cmd} failed"))
    }
}

fn wl_copy_ctrl_v(transcript: &str) -> Result<PasteResult, String> {
    let snapshot = crate::clipboard_snap::take();
    run_write_stdin("wl-copy", &[], transcript)?;
    let inject_ok = Command::new("wtype")
        .args(["-M", "ctrl", "-P", "v", "-m", "ctrl"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    crate::paste_session::begin(transcript.to_owned(), snapshot.clone(), inject_ok);
    thread::sleep(Duration::from_millis(PASTE_SETTLE_MS));
    let after = crate::clipboard_snap::get_text().unwrap_or_default();
    let snapshot_taken = snapshot.is_some();
    match restore_after_settle(transcript, &after, snapshot_taken, inject_ok) {
        sotto_core::paste::RestoreDecision::RestoreSnapshot => {
            if let Some(prev) = snapshot {
                let _ = crate::clipboard_snap::restore(&prev);
            }
        }
        sotto_core::paste::RestoreDecision::LeaveClipboard => {}
    }
    crate::paste_session::finish();
    Ok(if inject_ok {
        PasteResult::Pasted
    } else {
        PasteResult::LeftOnClipboard
    })
}