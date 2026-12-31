#[cfg(target_os = "macos")]
pub use crate::macos::clipboard::{get_text, restore, set_text, take, ClipboardSnapshot};

#[cfg(target_os = "windows")]
pub use crate::windows::clipboard::{get_text, restore, set_text, take, ClipboardSnapshot};

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use sotto_core::linux_tools::{run_capture, run_write_stdin, X11ClipboardTool};

    #[derive(Clone)]
    pub struct ClipboardSnapshot {
        text: Option<String>,
        primary: Option<String>,
    }

    pub fn take() -> Option<ClipboardSnapshot> {
        Some(ClipboardSnapshot {
            text: get_text(),
            primary: read_primary(),
        })
    }

    pub fn restore(snapshot: &ClipboardSnapshot) -> bool {
        let mut ok = true;
        if let Some(text) = &snapshot.text {
            ok &= set_text(text);
        } else {
            ok &= clear_text();
        }
        if crate::linux::session::is_x11()
            && let Some(primary) = &snapshot.primary
        {
            ok &= write_primary(primary);
        }
        ok
    }

    pub fn get_text() -> Option<String> {
        if crate::linux::session::is_wayland() {
            return run_capture("wl-paste", &["--no-newline"])
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .or_else(|| arboard::Clipboard::new().ok()?.get_text().ok());
        }
        if let Some(tool) = X11ClipboardTool::detect() {
            return read_clipboard(&tool);
        }
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    pub fn set_text(text: &str) -> bool {
        if crate::linux::session::is_wayland() && run_write_stdin("wl-copy", &[], text).is_ok() {
            return true;
        }
        if let Some(tool) = X11ClipboardTool::detect()
            && write_clipboard(&tool, text)
        {
            return true;
        }
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text.to_owned()))
            .is_ok()
    }

    fn clear_text() -> bool {
        set_text("")
    }

    fn read_clipboard(tool: &X11ClipboardTool) -> Option<String> {
        match tool {
            X11ClipboardTool::Xclip => run_capture("xclip", &["-selection", "clipboard", "-o"])
                .ok()
                .and_then(|b| String::from_utf8(b).ok()),
            X11ClipboardTool::Xsel => run_capture("xsel", &["--clipboard", "--output"])
                .ok()
                .and_then(|b| String::from_utf8(b).ok()),
        }
    }

    fn write_clipboard(tool: &X11ClipboardTool, text: &str) -> bool {
        match tool {
            X11ClipboardTool::Xclip => {
                run_write_stdin("xclip", &["-selection", "clipboard"], text).is_ok()
            }
            X11ClipboardTool::Xsel => run_write_stdin("xsel", &["--clipboard", "--input"], text).is_ok(),
        }
    }

    fn read_primary() -> Option<String> {
        let tool = X11ClipboardTool::detect()?;
        match tool {
            X11ClipboardTool::Xclip => run_capture("xclip", &["-selection", "primary", "-o"])
                .ok()
                .and_then(|b| String::from_utf8(b).ok()),
            X11ClipboardTool::Xsel => run_capture("xsel", &["--primary", "--output"])
                .ok()
                .and_then(|b| String::from_utf8(b).ok()),
        }
    }

    fn write_primary(text: &str) -> bool {
        let Some(tool) = X11ClipboardTool::detect() else {
            return false;
        };
        match tool {
            X11ClipboardTool::Xclip => {
                run_write_stdin("xclip", &["-selection", "primary"], text).is_ok()
            }
            X11ClipboardTool::Xsel => run_write_stdin("xsel", &["--primary", "--input"], text).is_ok(),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::{get_text, restore, set_text, take, ClipboardSnapshot};
