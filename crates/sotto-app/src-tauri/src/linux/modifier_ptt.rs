use std::sync::mpsc::Sender;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::{Modifier, ModifierPress};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::KEYSYM;
use x11rb::rust_connection::RustConnection;

pub struct ModifierPttMonitor {
    stop: mpsc::Sender<()>,
    thread: JoinHandle<()>,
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
        Some(ModifierPttMonitor { stop: stop_tx, thread })
    }
}

impl Drop for ModifierPttMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = self.thread.join();
    }
}

fn modifier_keycode(
    conn: &RustConnection,
    press: ModifierPress,
) -> Result<u8, String> {
    let keysym = match press.modifier {
        Modifier::Ctrl => {
            if press.right {
                KEYSYM::Control_R
            } else {
                KEYSYM::Control_L
            }
        }
        Modifier::Alt | Modifier::Option => {
            if press.right {
                KEYSYM::Alt_R
            } else {
                KEYSYM::Alt_L
            }
        }
        Modifier::Shift => {
            if press.right {
                KEYSYM::Shift_R
            } else {
                KEYSYM::Shift_L
            }
        }
        Modifier::Cmd => {
            if press.right {
                KEYSYM::Super_R
            } else {
                KEYSYM::Super_L
            }
        }
    };
    conn.keysym_to_keycode(keysym as u32)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .keycode
        .ok_or_else(|| "modifier keycode missing".to_owned())
}

fn key_down(conn: &RustConnection, keycode: u8) -> bool {
    let Ok(map) = conn.query_keymap().and_then(|c| c.reply()) else {
        return false;
    };
    let byte = map.keys[(keycode / 8) as usize];
    byte & (1 << (keycode % 8)) != 0
}