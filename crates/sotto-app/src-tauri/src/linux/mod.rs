pub mod session;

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
    raw_text: &str,
    settings: &sotto_core::settings::Settings,
    settings_window_focused: bool,
) -> crate::paste_types::PasteResult {
    if session::is_wayland() {
        wayland_paste::paste_transcript(raw_text, settings, settings_window_focused)
    } else {
        x11_paste::paste_transcript(raw_text, settings, settings_window_focused)
    }
}

pub fn install_escape(cancel_tx: std::sync::mpsc::Sender<()>) -> Option<EscapeCapture> {
    if session::is_x11() {
        x11_escape::EscapeCapture::install(cancel_tx)
    } else {
        None
    }
}

pub fn wayland_hotkey_notice() -> Option<&'static str> {
    if session::is_wayland() {
        Some("status.wayland.hotkeys")
    } else {
        None
    }
}

pub use wayland_portal::PortalHotkeys;