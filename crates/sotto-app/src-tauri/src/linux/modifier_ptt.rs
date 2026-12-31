use std::sync::mpsc::Sender;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::{Modifier, ModifierPress};
use x11rb::protocol::xproto::ConnectionExt;
use x11rb::rust_connection::RustConnection;
use xkeysym::key;

pub struct ModifierPttMonitor {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl ModifierPttMonitor {
    pub fn start(press: ModifierPress, event_tx: Sender<HotkeyEvent>) -> Option<ModifierPttMonitor> {
        if !super::session::is_x11() {
            return None;
        }
        let (stop_tx, stop_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sotto-x11-mod-ptt".into())
            .spawn(move || {
                let Ok((conn, _)) = RustConnection::connect(None) else {
                    return;
                };
                let Ok(keycode) = modifier_keycode(&conn, press) else {
                    return;
                };
                let mut armed = false;
                while stop_rx.recv_timeout(std::time::Duration::from_millis(12)).is_err() {
                    let down = key_down(&conn, keycode);
                    if down && !armed {
                        armed = true;
                        let _ = event_tx.send(HotkeyEvent::PushToTalkPress);
                    } else if armed && !down {
                        armed = false;
                        let _ = event_tx.send(HotkeyEvent::PushToTalkRelease);
                    }
                }
            })
            .ok()?;
        Some(ModifierPttMonitor {
            stop: stop_tx,
            thread: Some(thread),
        })
    }
}

impl Drop for ModifierPttMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn modifier_keycode(
    conn: &RustConnection,
    press: ModifierPress,
) -> Result<u8, String> {
    let keysym = match press.modifier {
        Modifier::Ctrl => {
            if press.right {
                key::Control_R
            } else {
                key::Control_L
            }
        }
        Modifier::Alt | Modifier::Option => {
            if press.right {
                key::Alt_R
            } else {
                key::Alt_L
            }
        }
        Modifier::Shift => {
            if press.right {
                key::Shift_R
            } else {
                key::Shift_L
            }
        }
        Modifier::Cmd => {
            if press.right {
                key::Super_R
            } else {
                key::Super_L
            }
        }
    };
    super::x11_keymap::keysym_to_keycode(conn, keysym)
}

fn key_down(conn: &RustConnection, keycode: u8) -> bool {
    let Ok(cookie) = conn.query_keymap() else {
        return false;
    };
    let Ok(map) = cookie.reply() else {
        return false;
    };
    let byte = map.keys[(keycode / 8) as usize];
    byte & (1 << (keycode % 8)) != 0
}