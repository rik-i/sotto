pub mod session;
pub mod focused_screen;
mod x11_keymap;

mod modifier_ptt;
mod sound;
mod wayland_paste;
mod wayland_portal;
mod x11_escape;
mod x11_inject;
mod x11_paste;

pub use modifier_ptt::ModifierPttMonitor;
pub use sound::{play_record_start_if_enabled, play_record_stop_if_enabled};

pub type EscapeCapture = x11_escape::EscapeCapture;

pub fn overlay_supported() -> bool {
    session::overlay_supported()
}

pub fn global_escape_active(capture: &Option<EscapeCapture>) -> bool {
    session::is_x11() && capture.is_some()
}

pub fn paste_transcript(
    committed: &str,
    settings_window_focused: bool,
) -> crate::paste_types::PasteResult {
    if session::is_wayland() {
        wayland_paste::paste_transcript(committed, settings_window_focused)
    } else {
        x11_paste::paste_transcript(committed, settings_window_focused)
    }
}

pub use wayland_portal::PortalHotkeys;