pub use crate::paste_types::PasteResult;

#[cfg(target_os = "macos")]
pub use crate::macos::{
    paste::paste_transcript,
    sound::{play_record_start_if_enabled, play_record_stop_if_enabled},
    escape::EscapeCapture,
    modifier_ptt::ModifierPttMonitor,
};

#[cfg(target_os = "windows")]
pub use crate::windows::{
    paste_transcript, play_record_start_if_enabled, play_record_stop_if_enabled, EscapeCapture,
    ModifierPttMonitor,
};

#[cfg(all(unix, not(target_os = "macos")))]
pub use crate::linux::{
    paste_transcript, play_record_start_if_enabled, play_record_stop_if_enabled, EscapeCapture,
    ModifierPttMonitor, wayland_hotkey_notice,
};

#[cfg(target_os = "macos")]
pub fn overlay_supported() -> bool {
    true
}

#[cfg(target_os = "windows")]
pub fn overlay_supported() -> bool {
    true
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn overlay_supported() -> bool {
    crate::linux::overlay_supported()
}

#[cfg(target_os = "macos")]
pub fn global_escape_active(capture: &Option<EscapeCapture>) -> bool {
    crate::macos::accessibility::is_trusted(false) && capture.is_some()
}

#[cfg(target_os = "windows")]
pub fn global_escape_active(capture: &Option<EscapeCapture>) -> bool {
    crate::windows::global_escape_active(capture)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn global_escape_active(capture: &Option<EscapeCapture>) -> bool {
    crate::linux::global_escape_active(capture)
}