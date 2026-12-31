use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, KeyButMask, ModMask};
use x11rb::rust_connection::RustConnection;

pub struct EscapeCapture {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl EscapeCapture {
    pub fn install(cancel_tx: mpsc::Sender<()>) -> Option<EscapeCapture> {
        if !super::session::is_x11() {
            return None;
        }
        let (stop_tx, stop_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("sotto-x11-esc".into())
            .spawn(move || {
                let Ok((conn, screen_idx)) = RustConnection::connect(None) else {
                    let _ = ready_tx.send(false);
                    return;
                };
                let screen = &conn.setup().roots[screen_idx];
                let Ok(escape_code) =
                    super::x11_keymap::keysym_to_keycode(&conn, xkeysym::key::Escape)
                else {
                    let _ = ready_tx.send(false);
                    return;
                };
                let masks = lock_masks();
                let mut grabbed = Vec::new();
                for mask in masks {
                    let cookie = match conn.grab_key(
                        false,
                        screen.root,
                        ModMask::from(mask),
                        escape_code,
                        x11rb::protocol::xproto::GrabMode::ASYNC,
                        x11rb::protocol::xproto::GrabMode::ASYNC,
                    ) {
                        Ok(cookie) => cookie,
                        Err(_) => {
                            ungrab_all(&conn, screen.root, escape_code, &grabbed);
                            let _ = ready_tx.send(false);
                            return;
                        }
                    };
                    if cookie.check().is_err() {
                        ungrab_all(&conn, screen.root, escape_code, &grabbed);
                        let _ = ready_tx.send(false);
                        return;
                    }
                    grabbed.push(mask);
                }
                let _ = conn.flush();
                let mut held = escape_down(&conn, escape_code);
                let _ = ready_tx.send(true);
                while stop_rx.recv_timeout(std::time::Duration::from_millis(40)).is_err() {
                    while let Ok(Some(event)) = conn.poll_for_event() {
                        use x11rb::protocol::Event;
                        match event {
                            Event::KeyPress(kp) if kp.detail == escape_code => {
                                if held {
                                    continue;
                                }
                                held = true;
                                if modifiers_clear(kp.state) {
                                    let _ = cancel_tx.send(());
                                }
                            }
                            Event::KeyRelease(kr) if kr.detail == escape_code => {
                                held = false;
                            }
                            _ => {}
                        }
                    }
                }
                ungrab_all(&conn, screen.root, escape_code, &grabbed);
            })
            .ok()?;
        match ready_rx.recv_timeout(std::time::Duration::from_millis(800)) {
            Ok(true) => Some(EscapeCapture {
                stop: stop_tx,
                thread: Some(handle),
            }),
            _ => {
                let _ = stop_tx.send(());
                let _ = handle.join();
                None
            }
        }
    }
}

impl Drop for EscapeCapture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn lock_masks() -> [u16; 8] {
    let lock = u16::from(ModMask::LOCK);
    let num = u16::from(ModMask::M2);
    let scroll = u16::from(ModMask::M5);
    [
        0,
        lock,
        num,
        lock | num,
        scroll,
        lock | scroll,
        num | scroll,
        lock | num | scroll,
    ]
}

fn modifiers_clear(state: KeyButMask) -> bool {
    let bits = u16::from(state);
    let locks = u16::from(ModMask::LOCK) | u16::from(ModMask::M2) | u16::from(ModMask::M5);
    bits & !locks == 0
}

fn escape_down(conn: &RustConnection, keycode: u8) -> bool {
    let Ok(cookie) = conn.query_keymap() else {
        return false;
    };
    let Ok(reply) = cookie.reply() else {
        return false;
    };
    let idx = (keycode / 8) as usize;
    let bit = 1u8 << (keycode % 8);
    reply.keys.get(idx).is_some_and(|byte| byte & bit != 0)
}

fn ungrab_all(conn: &RustConnection, root: u32, keycode: u8, masks: &[u16]) {
    for mask in masks {
        let _ = conn.ungrab_key(keycode, root, ModMask::from(*mask));
    }
    let _ = conn.flush();
}
