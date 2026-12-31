pub mod clipboard;
pub mod escape;
pub mod focused_screen;
pub mod inject;
pub mod modifier_ptt;
pub mod paste;
pub mod sound;

pub use escape::EscapeCapture;
pub use modifier_ptt::ModifierPttMonitor;
pub use paste::paste_transcript;
pub use sound::{play_record_start_if_enabled, play_record_stop_if_enabled};

pub fn overlay_supported() -> bool {
    true
}

pub fn global_escape_active(capture: &Option<EscapeCapture>) -> bool {
    capture.is_some()
}