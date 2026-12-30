use sotto_core::settings::UiLanguage;
use sotto_core::strings::text;

use crate::paste_types::{PasteBlockedReason, PasteResult};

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