use sotto_core::settings::UiLanguage;
use sotto_core::strings::text;
use tauri::{AppHandle, Manager};

use crate::paste_types::{PasteBlockedReason, PasteResult};
use crate::{ShellState, StatusState};

pub fn blocked_message(reason: &PasteBlockedReason, ui: UiLanguage) -> String {
    let key = match reason {
        PasteBlockedReason::Accessibility => "status.error.accessibility",
        PasteBlockedReason::ClipboardWrite => "status.error.clipboard_write",
        PasteBlockedReason::LinuxNoClipboardTool => "status.error.linux_no_xclip",
        PasteBlockedReason::WaylandNoPasteTools => "status.error.wayland_no_paste_tools",
    };
    text(ui, key).to_owned()
}

pub fn paste_error_message(result: &PasteResult, ui: UiLanguage) -> Option<String> {
    match result {
        PasteResult::SkippedAppFocused => Some(text(ui, "status.error.paste_skipped").to_owned()),
        PasteResult::LeftOnClipboard => Some(text(ui, "status.error.paste_left_clipboard").to_owned()),
        PasteResult::Blocked(reason) => Some(blocked_message(reason, ui)),
        _ => None,
    }
}

pub fn is_paste_skipped_notice(message: &str, ui: UiLanguage) -> bool {
    message == text(ui, "status.error.paste_skipped")
}

pub fn report_paste_result(app: &AppHandle, result: &PasteResult) {
    let ui = app
        .state::<std::sync::Mutex<ShellState>>()
        .lock()
        .expect("shell")
        .ui_language;
    match result {
        PasteResult::Nothing | PasteResult::Pasted => {
            let state = app.state::<std::sync::Mutex<ShellState>>();
            let mut shell = state.lock().expect("shell");
            let from = shell.status;
            shell.status = StatusState::Idle;
            shell.recording_mode = None;
            shell.partial.clear();
            shell.error = None;
            crate::shell_report::log_status_change(from, StatusState::Idle);
            drop(shell);
            crate::refresh_all_windows(app);
            crate::tray_menu::sync_tray_from_app(app);
        }
        PasteResult::SkippedAppFocused
        | PasteResult::LeftOnClipboard
        | PasteResult::Blocked(_) => {
            if let Some(message) = paste_error_message(result, ui) {
                crate::shell_report::enter_error(app, message, false);
            }
            let state = app.state::<std::sync::Mutex<ShellState>>();
            let mut shell = state.lock().expect("shell");
            shell.recording_mode = None;
            shell.partial.clear();
            drop(shell);
            crate::tray_menu::sync_tray_from_app(app);
        }
    }
}
