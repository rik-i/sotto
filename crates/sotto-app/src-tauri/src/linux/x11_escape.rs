use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, ModMask};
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
        let handle = thread::Builder::new()
            .name("sotto-x11-esc".into())
            .spawn(move || {
                let Ok((conn, screen_idx)) = RustConnection::connect(None) else {
                    return;
                };
                let screen = &conn.setup().roots[screen_idx];
                let escape_code = match conn
                    .keysym_to_keycode(x11rb::protocol::xproto::KEYSYM::Escape as u32)
                    .and_then(|r| r.reply())
                {
                    Ok(reply) => reply.keycode,
                    Err(_) => None,
                };
                let Some(escape_code) = escape_code else { return };
                if conn
                    .grab_key(
                        false,
                        screen.root,
                        ModMask::from(0),
                        escape_code,
                        x11rb::protocol::xproto::GrabMode::ASYNC,
                        x11rb::protocol::xproto::GrabMode::ASYNC,
                    )
                    .is_err()
                {
                    return;
                }
                let _ = conn.flush();
                let mut cancel = Some(cancel_tx);
                while stop_rx.recv_timeout(std::time::Duration::from_millis(40)).is_err() {
                    while let Ok(Some(event)) = conn.poll_for_event() {
                        use x11rb::protocol::Event;
                        if let Event::KeyPress(kp) = event
                            && kp.detail == escape_code
                        {
                            if let Some(tx) = cancel.take() {
                                let _ = tx.send(());
                            }
                        }
                    }
                }
                let _ = conn.ungrab_key(escape_code, screen.root, ModMask::from(0));
                let _ = conn.flush();
            })
            .ok()?;
        Some(EscapeCapture {
            stop: stop_tx,
            thread: Some(handle),
        })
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